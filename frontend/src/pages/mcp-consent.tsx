import { useEffect, useState } from 'react'
import { useSearchParams } from 'react-router-dom'
import { ArrowLeft, Check, ShieldCheck } from 'lucide-react'
import { useI18n } from '@/i18n/context'
import { APP_NAME } from '@/config/env'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from '@/components/ui/card'
import { Separator } from '@/components/ui/separator'

interface ConsentDetails {
  client_name: string
  user_email: string
  scopes: string[]
}

export default function McpConsentPage() {
  const [params] = useSearchParams()
  const { t, currentLang, changeLanguage } = useI18n()
  const requestId = params.get('request_id') ?? ''
  const csrf = params.get('csrf') ?? ''
  const [details, setDetails] = useState<ConsentDetails | null>(null)
  const [error, setError] = useState('')

  useEffect(() => {
    if (!/^[0-9a-f-]{36}$/i.test(requestId) || !/^[A-Za-z0-9]{64}$/.test(csrf)) {
      setError(t('mcp.consent.invalid'))
      return
    }
    const query = new URLSearchParams({ request_id: requestId, csrf })
    fetch(`/api/oauth/authorize/details?${query}`, { credentials: 'include', cache: 'no-store' })
      .then(async (response) => {
        if (!response.ok) throw new Error(t('mcp.consent.session'))
        return response.json() as Promise<ConsentDetails>
      })
      .then(setDetails)
      .catch((reason: Error) => setError(reason.message))
  }, [requestId, csrf, t])

  return (
    <main className="min-h-screen bg-background px-4 py-8 text-foreground sm:py-14">
      <div className="mx-auto max-w-2xl">
        <header className="mb-8 flex items-center justify-between">
          <a href="/admin" className="flex items-center gap-3 font-semibold tracking-tight">
            <img src="/favicon.svg" alt="" className="h-9 w-9" />
            <span>{APP_NAME}</span>
          </a>
          <div className="flex gap-1" aria-label={t('tenders.language')}>
            {(['es', 'en'] as const).map((lang) => (
              <Button key={lang} size="sm" variant={currentLang === lang ? 'secondary' : 'ghost'} onClick={() => changeLanguage(lang)}>
                {lang.toUpperCase()}
              </Button>
            ))}
          </div>
        </header>

        <Card className="overflow-hidden">
          <CardHeader className="border-b bg-muted/30 px-6 py-7 sm:px-8">
            <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-xl border bg-background text-primary">
              <ShieldCheck aria-hidden="true" />
            </div>
            <CardTitle className="text-2xl">{t('mcp.consent.title')}</CardTitle>
            <CardDescription>{t('mcp.consent.description')}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-6 px-6 py-7 sm:px-8">
            {error && <div role="alert" className="rounded-md border border-destructive/30 bg-destructive/5 p-3 text-sm text-destructive">{error}</div>}
            {!details && !error && <p className="text-sm text-muted-foreground">{t('common.loading')}</p>}
            {details && <>
              <section>
                <p className="text-sm text-muted-foreground">{t('mcp.consent.client_label')}</p>
                <h2 className="mt-1 text-lg font-semibold">{details.client_name}</h2>
                <p className="text-sm text-muted-foreground">{t('mcp.consent.account', { email: details.user_email })}</p>
              </section>
              <Separator />
              <section>
                <h3 className="mb-3 text-sm font-medium">{t('mcp.consent.permissions')}</h3>
                {details.scopes.map((scope) => (
                  <div key={scope} className="flex gap-3 rounded-lg border p-4">
                    <Check className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                    <div><p className="text-sm font-medium">{t('mcp.consent.read_title')}</p><p className="mt-1 text-sm text-muted-foreground">{t('mcp.consent.read_description')}</p><code className="mt-2 inline-block text-xs">{scope}</code></div>
                  </div>
                ))}
              </section>
              <p className="text-xs leading-relaxed text-muted-foreground">{t('mcp.consent.revoke_note')}</p>
            </>}
          </CardContent>
          {details && <CardFooter className="border-t bg-muted/20 px-6 py-5 sm:px-8">
            <form method="post" action="/api/oauth/authorize/decision" className="flex w-full flex-col-reverse gap-2 sm:flex-row sm:justify-end">
              <input type="hidden" name="request_id" value={requestId} />
              <input type="hidden" name="csrf" value={csrf} />
              <Button type="submit" variant="outline" name="decision" value="deny">{t('mcp.consent.cancel')}</Button>
              <Button type="submit" name="decision" value="approve">{t('mcp.consent.approve')}</Button>
            </form>
          </CardFooter>}
          <div className="border-t px-6 py-4 text-xs text-muted-foreground sm:px-8">
            <a href="/admin" className="inline-flex items-center gap-1 hover:text-foreground"><ArrowLeft size={13} />{t('mcp.consent.back')}</a>
          </div>
        </Card>
        <p className="mt-5 text-center text-xs text-muted-foreground">{t('tenders.auth_footer')}</p>
      </div>
    </main>
  )
}
