import { useEffect, useMemo, useState } from 'react'
import {
  IconArrowRightDashed,
  IconBriefcase,
  IconDeviceLaptop,
  IconMoon,
  IconSearch,
  IconSun,
} from '@tabler/icons-react'
import { useSearch } from '@/context/search-context'
import { useTheme } from '@/context/theme-context'
import { useI18n } from '@/i18n/context'
import { router } from '@/lib/router-singleton'
import {
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
} from '@/components/ui/command'
import { DialogDescription, DialogTitle } from '@/components/ui/dialog'
import { DynamicSidebarData } from './layout/data/dynamic-sidebar-data'
import { ScrollArea } from './ui/scroll-area'

interface TenderSearchResult {
  source_id: string
  tender_key?: string
  title?: string
  contracting_authority?: string
  expediente?: string
  detail_url?: string
  amount_without_vat_eur?: number
  source: string
  source_name?: string
}

interface NavigationItem {
  title: string
  url: string
}

export function CommandMenu() {
  const { t, currentLang } = useI18n()
  const { setTheme } = useTheme()
  const { open, setOpen } = useSearch()
  const [searchQuery, setSearchQuery] = useState('')
  const [results, setResults] = useState<TenderSearchResult[]>([])
  const [isLoading, setIsLoading] = useState(false)
  const sidebarData = DynamicSidebarData()
  const query = searchQuery.trim()

  const navigationItems = useMemo(
    () => sidebarData.navGroups.flatMap((group) =>
      group.items.flatMap((item) => item.url
        ? [{ title: item.title, url: item.url }]
        : (item.items ?? []).map((subItem) => ({ title: subItem.title, url: subItem.url }))),
    ),
    [sidebarData],
  )

  useEffect(() => {
    if (!query) {
      setResults([])
      setIsLoading(false)
      return
    }
    const controller = new AbortController()
    const timeoutId = window.setTimeout(async () => {
      setIsLoading(true)
      try {
        const params = new URLSearchParams({ q: query, limit: '8' })
        const response = await fetch(`/api/tenders?${params}`, { signal: controller.signal })
        if (response.status === 401) {
          window.location.assign('/login')
          return
        }
        if (!response.ok) throw new Error(`Tender search failed (${response.status})`)
        const payload = await response.json() as { items: TenderSearchResult[] }
        setResults(payload.items)
      } catch (error) {
        if (!controller.signal.aborted) {
          console.error('Tender search error:', error)
          setResults([])
        }
      } finally {
        if (!controller.signal.aborted) setIsLoading(false)
      }
    }, 250)
    return () => {
      window.clearTimeout(timeoutId)
      controller.abort()
    }
  }, [query])

  function closeAndRun(command: () => unknown) {
    setOpen(false)
    setSearchQuery('')
    command()
  }

  const moneyLocale = currentLang === 'es' ? 'es-ES' : 'en-US'

  return (
    <CommandDialog
      modal
      open={open}
      onOpenChange={(nextOpen) => {
        setOpen(nextOpen)
        if (!nextOpen) setSearchQuery('')
      }}
    >
      <DialogTitle className="sr-only">{t('command_menu_title')}</DialogTitle>
      <DialogDescription className="sr-only">{t('command_menu_description')}</DialogDescription>
      <CommandInput
        placeholder={t('command_menu_placeholder')}
        value={searchQuery}
        onValueChange={setSearchQuery}
      />
      <CommandList>
        <ScrollArea type="hover" className="h-80 pr-1">
          {query && (
            <CommandGroup heading={t('command_tenders')}>
              {isLoading ? (
                <CommandItem disabled value={`loading-${query}`}>
                  <IconSearch className="mr-2 size-4 animate-spin" />{t('searching')}
                </CommandItem>
              ) : results.map((tender) => {
                const title = tender.title || t('tenders.no_title')
                const sourceLabel = tender.source === 'aggregated'
                  ? t('tenders.aggregated')
                  : tender.source === 'placsp'
                    ? 'PLACSP'
                    : tender.source_name || tender.source
                const subtitle = tender.contracting_authority || tender.expediente || sourceLabel
                const amount = tender.amount_without_vat_eur == null
                  ? ''
                  : ` · ${new Intl.NumberFormat(moneyLocale).format(tender.amount_without_vat_eur)} €`
                return (
                  <CommandItem
                    key={tender.tender_key ?? tender.source_id}
                    value={`${title} ${subtitle}`}
                    onSelect={() => closeAndRun(() => {
                      if (tender.detail_url) window.open(tender.detail_url, '_blank', 'noopener,noreferrer')
                      else router.visit(`/admin/tenders?q=${encodeURIComponent(query)}`)
                    })}
                  >
                    <IconBriefcase className="mr-2 size-4 shrink-0 text-muted-foreground" />
                    <span className="min-w-0 flex-1 truncate">{title}</span>
                    <span className="ml-3 max-w-48 truncate text-xs text-muted-foreground">{subtitle}{amount}</span>
                  </CommandItem>
                )
              })}
              {!isLoading && results.length === 0 && (
                <CommandEmpty>{t('command_no_tender_results')}</CommandEmpty>
              )}
            </CommandGroup>
          )}

          <CommandGroup heading={t('command_pages')}>
            {navigationItems.map((item) => (
              <CommandItem
                key={item.url}
                value={`${item.title} ${item.url}`}
                onSelect={() => closeAndRun(() => router.visit(item.url))}
              >
                <IconArrowRightDashed className="mr-2 size-4 text-muted-foreground" />
                {item.title}
              </CommandItem>
            ))}
          </CommandGroup>

          {!query && (
            <>
              <CommandSeparator />
              <CommandGroup heading={t('command_theme')}>
                <CommandItem onSelect={() => closeAndRun(() => setTheme('light'))}>
                  <IconSun className="mr-2 size-4" />{t('command_theme_light')}
                </CommandItem>
                <CommandItem onSelect={() => closeAndRun(() => setTheme('dark'))}>
                  <IconMoon className="mr-2 size-4" />{t('command_theme_dark')}
                </CommandItem>
                <CommandItem onSelect={() => closeAndRun(() => setTheme('system'))}>
                  <IconDeviceLaptop className="mr-2 size-4" />{t('command_theme_system')}
                </CommandItem>
              </CommandGroup>
            </>
          )}
        </ScrollArea>
      </CommandList>
    </CommandDialog>
  )
}
