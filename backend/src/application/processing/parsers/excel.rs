use std::io::Cursor;
use std::time::Instant;

use calamine::{
    CellType, DataType, ExcelDateTime, Range, Reader, ReaderRef, open_workbook_auto_from_rs,
};
use rayon::prelude::*;
use serde_json::Value;

use crate::application::processing::parsers::ParseLimits;
use crate::application::processing::timing::process_cpu_time;
use crate::core::errors::{CoreError, CoreResult};
use crate::domain::processing::entities::{
    FileFormat, ParseError, ParseOptions, ParseStats, ParsedFile, Timings,
};

/// Parse with the default limits — convenience for tests and the perf harness.
pub fn parse(bytes: &[u8], format: FileFormat, opts: &ParseOptions) -> CoreResult<ParsedFile> {
    parse_with_limits(bytes, format, opts, ParseLimits::default())
}

pub fn parse_with_limits(
    bytes: &[u8],
    format: FileFormat,
    opts: &ParseOptions,
    limits: ParseLimits,
) -> CoreResult<ParsedFile> {
    // xlsx/ods are zip containers — reject a bomb from the central directory
    // before calamine inflates anything.
    if matches!(format, FileFormat::Xlsx | FileFormat::Ods) {
        limits.check_zip(bytes)?;
    }

    // Fast path: a count-only xlsx parse streams `<row>` elements instead of
    // building calamine's dense matrix (batch jobs, stats).
    if opts.count_only && matches!(format, FileFormat::Xlsx) {
        match super::xlsx_stream::count(bytes, opts) {
            Ok(parsed) => return Ok(parsed),
            // Fall through to the reference parser on anything unexpected.
            Err(e) => tracing::debug!("xlsx stream count fell back to calamine: {e}"),
        }
    }

    let start = Instant::now();
    let cpu_start = process_cpu_time();

    let t_open = Instant::now();
    let mut workbook = open_workbook_auto_from_rs(Cursor::new(bytes))
        .map_err(|e| CoreError::ParseError(format!("Cannot open workbook: {e}")))?;

    let sheet_names = workbook.sheet_names().to_owned();
    let sheet_name = sheet_names
        .get(opts.sheet)
        .ok_or_else(|| CoreError::BadRequest(format!("Sheet {} not found", opts.sheet)))?
        .clone();
    let open_ms = t_open.elapsed().as_millis();

    // `xlsx`/`xlsb` expose a borrowed `Range<DataRef>` — cells point straight at
    // the shared-string table instead of `worksheet_range` cloning all 1M+ of
    // them into owned `String`s first. `xls`/`ods` only have the owned path.
    let t_read = Instant::now();
    let mut timings = Timings {
        open_ms,
        ..Default::default()
    };
    match format {
        FileFormat::Xlsx => {
            let range = workbook
                .worksheet_range_ref(&sheet_name)
                .map_err(|e| CoreError::ParseError(format!("Cannot read sheet: {e}")))?;
            timings.read_ms = t_read.elapsed().as_millis();
            guard_size(&range, limits.max_cells)?;
            assemble(&range, format, opts, start, cpu_start, timings)
        }
        // `xls` / `ods` only expose the owned `Range<Data>` path.
        _ => {
            let range = workbook
                .worksheet_range(&sheet_name)
                .map_err(|e| CoreError::ParseError(format!("Cannot read sheet: {e}")))?;
            timings.read_ms = t_read.elapsed().as_millis();
            guard_size(&range, limits.max_cells)?;
            assemble(&range, format, opts, start, cpu_start, timings)
        }
    }
}

/// Reject a sheet whose dense cell count is over `max_cells`, before we build
/// a second copy of it as JSON values or a multi-hundred-MB response.
///
/// calamine has already materialised the sheet at this point (no streaming
/// API), so this bounds the blast radius rather than preventing the first
/// allocation.
fn guard_size<D: CellType>(range: &Range<D>, max_cells: u64) -> CoreResult<()> {
    let (height, width) = range.get_size();
    let cells = (height as u64).saturating_mul(width as u64);
    if cells > max_cells {
        return Err(CoreError::BadRequest(format!(
            "sheet has {cells} cells ({height}x{width}); the limit is {max_cells}"
        )));
    }
    Ok(())
}

/// Shared row-processing over either `Range<Data>` (owned) or `Range<DataRef>`
/// (borrowed) — the only difference the caller sees is which one it hands in.
fn assemble<D: CellType + DataType + Sync>(
    range: &Range<D>,
    format: FileFormat,
    opts: &ParseOptions,
    start: Instant,
    cpu_start: std::time::Duration,
    mut timings: Timings,
) -> CoreResult<ParsedFile> {
    let width = range.width();
    let all_rows: Vec<&[D]> = range.rows().collect();

    // Advance past the skipped leading rows.
    let mut idx = opts.skip_rows.min(all_rows.len());

    // Header row (or synthetic A/B/C… names).
    let columns: Vec<String> = if opts.has_headers {
        match all_rows.get(idx) {
            Some(row) => {
                idx += 1;
                row.iter().map(cell_to_header).collect()
            }
            None => return Ok(empty_result(format, start)),
        }
    } else {
        (0..width).map(col_letter).collect()
    };
    let column_count = columns.len() as u32;

    // Rows consumed before the body — used to reconstruct 1-based row numbers.
    let header_offset = idx as u64;
    let body = &all_rows[idx..];
    let total_rows = body.len() as u64;

    // Batch jobs only keep the stats, so skip building `data` entirely.
    let t_convert = Instant::now();
    let (data, errors) = if opts.count_only {
        (Vec::new(), Vec::new())
    } else {
        let lo = opts.offset.min(body.len());
        let hi = match opts.max_rows {
            Some(max) => lo.saturating_add(max).min(body.len()),
            None => body.len(),
        };
        convert_rows(&body[lo..hi], header_offset + lo as u64)
    };
    timings.convert_ms = t_convert.elapsed().as_millis();
    timings.parse_ms = start.elapsed().as_millis();
    timings.parse_cpu_ms = process_cpu_time().saturating_sub(cpu_start).as_millis();

    Ok(ParsedFile {
        format,
        stats: ParseStats {
            total_rows,
            returned_rows: data.len() as u64,
            columns: column_count,
            elapsed_ms: timings.parse_ms,
        },
        columns,
        data,
        errors,
        timings,
    })
}

/// Convert a window of spreadsheet rows into JSON cells, in parallel.
///
/// `first_row_offset` is the count of rows before `window[0]` (skipped rows +
/// header), so cell-error messages can report a correct 1-based row number.
fn convert_rows<D: DataType + Sync>(
    window: &[&[D]],
    first_row_offset: u64,
) -> (Vec<Vec<Value>>, Vec<ParseError>) {
    let converted: Vec<(Vec<Value>, Vec<ParseError>)> = window
        .par_iter()
        .enumerate()
        .map(|(i, row)| {
            let row_num = first_row_offset + i as u64 + 1;
            let mut errs = Vec::new();
            let cells = row
                .iter()
                .map(|c| cell_to_value(c, row_num, &mut errs))
                .collect();
            (cells, errs)
        })
        .collect();

    let mut data = Vec::with_capacity(converted.len());
    let mut errors = Vec::new();
    for (cells, errs) in converted {
        data.push(cells);
        if !errs.is_empty() {
            errors.extend(errs);
        }
    }
    (data, errors)
}

fn cell_to_value<D: DataType>(cell: &D, row: u64, errors: &mut Vec<ParseError>) -> Value {
    if cell.is_empty() {
        return Value::Null;
    }
    if let Some(datetime) = cell.get_datetime() {
        return excel_datetime_to_string(datetime)
            .map(Value::String)
            .unwrap_or(Value::Null);
    }
    if let Some(datetime) = cell.get_datetime_iso() {
        return Value::String(datetime.to_string());
    }
    if cell.is_duration_iso() {
        return Value::Null;
    }
    if let Some(s) = cell.get_string() {
        return Value::String(s.to_string());
    }
    if let Some(i) = cell.get_int() {
        return Value::Number(i.into());
    }
    if let Some(f) = cell.get_float() {
        return serde_json::Number::from_f64(f)
            .map(Value::Number)
            .unwrap_or(Value::Null);
    }
    if let Some(b) = cell.get_bool() {
        return Value::Bool(b);
    }
    if let Some(e) = cell.get_error() {
        errors.push(ParseError {
            row,
            message: format!("Cell error: {e:?}"),
        });
    }
    Value::Null
}

fn excel_datetime_to_string(datetime: ExcelDateTime) -> Option<String> {
    use time::{Date, Month, PrimitiveDateTime, Time, macros::format_description};

    let (year, month, day, hour, minute, second, millisecond) = datetime.to_ymd_hms_milli();
    // Excel's 1900 date system includes the fictitious 1900-02-29. Chrono's
    // former conversion normalized that serial to February 28; preserve it.
    let day = if (year, month, day) == (1900, 2, 29) {
        28
    } else {
        day
    };
    let date = Date::from_calendar_date(i32::from(year), Month::try_from(month).ok()?, day).ok()?;
    let time = Time::from_hms_milli(hour, minute, second, millisecond).ok()?;
    let datetime = PrimitiveDateTime::new(date, time);
    let formatted = datetime
        .format(&format_description!(
            "[year]-[month]-[day] [hour]:[minute]:[second]"
        ))
        .ok()?;
    if millisecond == 0 {
        Some(formatted)
    } else {
        Some(format!(
            "{formatted}.{}",
            format!("{millisecond:03}").trim_end_matches('0')
        ))
    }
}

fn cell_to_header<D: DataType>(cell: &D) -> String {
    if let Some(s) = cell.get_string() {
        return s.trim().to_string();
    }
    if let Some(i) = cell.get_int() {
        return i.to_string();
    }
    if let Some(f) = cell.get_float() {
        return f.to_string();
    }
    String::new()
}

fn col_letter(i: usize) -> String {
    let mut n = i;
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s
}

fn empty_result(format: FileFormat, start: Instant) -> ParsedFile {
    ParsedFile {
        format,
        columns: vec![],
        data: vec![],
        stats: ParseStats {
            total_rows: 0,
            returned_rows: 0,
            columns: 0,
            elapsed_ms: start.elapsed().as_millis(),
        },
        errors: vec![],
        timings: Timings {
            parse_ms: start.elapsed().as_millis(),
            ..Default::default()
        },
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::domain::processing::entities::ParseOptions;

    fn fixture() -> Vec<u8> {
        std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/ventas.xlsx"
        ))
        .expect("fixture")
    }

    #[test]
    fn reads_the_sample_sheet() {
        let out = parse(&fixture(), FileFormat::Xlsx, &ParseOptions::default()).unwrap();
        assert!(matches!(out.format, FileFormat::Xlsx));
        assert!(!out.columns.is_empty());
        assert!(out.stats.total_rows >= 1);
        assert_eq!(out.stats.columns as usize, out.columns.len());
    }

    #[test]
    fn excel_serial_dates_keep_the_previous_text_representation() {
        let datetime = ExcelDateTime::new(45943.541, calamine::ExcelDateTimeType::DateTime, false);
        assert_eq!(
            excel_datetime_to_string(datetime).as_deref(),
            Some("2025-10-13 12:59:02.4")
        );

        let fictitious_leap_day =
            ExcelDateTime::new(60.0, calamine::ExcelDateTimeType::DateTime, false);
        assert_eq!(
            excel_datetime_to_string(fictitious_leap_day).as_deref(),
            Some("1900-02-28 00:00:00")
        );
    }

    #[test]
    fn sheet_out_of_range_errors() {
        let mut o = ParseOptions::default();
        o.sheet = 9;
        let err = parse(&fixture(), FileFormat::Xlsx, &o).unwrap_err();
        assert!(err.to_string().to_lowercase().contains("sheet"));
    }

    #[test]
    fn zip_guard_rejects_oversized_uncompressed() {
        let limits = ParseLimits {
            max_cells: u64::MAX,
            max_uncompressed_bytes: 1024, // 1 KiB — the fixture blows past this
        };
        let err = parse_with_limits(
            &fixture(),
            FileFormat::Xlsx,
            &ParseOptions::default(),
            limits,
        )
        .unwrap_err();
        assert!(err.to_string().contains("uncompressed"));
    }

    #[test]
    fn cell_cap_rejects_large_sheet() {
        let limits = ParseLimits {
            max_cells: 4,
            max_uncompressed_bytes: u64::MAX,
        };
        let err = parse_with_limits(
            &fixture(),
            FileFormat::Xlsx,
            &ParseOptions::default(),
            limits,
        )
        .unwrap_err();
        assert!(err.to_string().contains("the limit is 4"));
    }
}
