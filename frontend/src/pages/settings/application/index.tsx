import { useEffect, useState } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Tabs, TabsContent, TabsList, TabsTrigger } from '@/components/ui/tabs'
import { useI18n } from '@/i18n/context'
import { axios } from '@/lib/axios'
import { endpoints } from '@/lib/endpoints'
import { useAuthStore } from '@/lib/auth'
import { SettingLayout } from '@/layouts'
import { toast } from 'sonner'
import ContentSection from '../components/content-section'

type Settings = {
  tender_default_period: string
  tender_default_max_amount: number
  enabled_tender_sources: string[]
}

const initial: Settings = {
  tender_default_period: 'month',
  tender_default_max_amount: 70000,
  enabled_tender_sources: ['placsp', 'aggregated'],
}

export default function ApplicationSettingsPage() {
  const { t } = useI18n()
  const isAdmin = useAuthStore(
    (state) => state.user?.role === 'admin' || state.roles.includes('admin'),
  )
  const [settings, setSettings] = useState(initial)
  const [loading, setLoading] = useState(true)
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    if (!isAdmin) return
    axios.get<Settings>(endpoints.settings.application)
      .then(({ data }) => setSettings(data))
      .catch(() => toast.error(t('something_went_wrong')))
      .finally(() => setLoading(false))
  }, [isAdmin, t])

  function toggleSource(source: string, enabled: boolean) {
    setSettings((current) => ({
      ...current,
      enabled_tender_sources: enabled
        ? [...current.enabled_tender_sources, source]
        : current.enabled_tender_sources.filter((item) => item !== source),
    }))
  }

  async function save(event: React.FormEvent) {
    event.preventDefault()
    setSaving(true)
    try {
      const { data } = await axios.put<Settings>(endpoints.settings.application, settings)
      setSettings(data)
      toast.success(t('application_settings_saved'))
    } catch {
      toast.error(t('something_went_wrong'))
    } finally {
      setSaving(false)
    }
  }

  return (
    <SettingLayout title={t('application_settings')}>
      <ContentSection
        title={t('application_settings')}
        desc={t('application_settings_description')}
      >
        {!isAdmin ? (
          <p className='text-sm text-destructive'>{t('admin_only_settings')}</p>
        ) : (
          <form onSubmit={save} className='space-y-8'>
            <Tabs defaultValue='search' className='space-y-6'>
              <TabsList className='grid h-auto w-full grid-cols-3'>
                <TabsTrigger value='search'>{t('application_tab_search')}</TabsTrigger>
                <TabsTrigger value='sources'>{t('application_tab_sources')}</TabsTrigger>
                <TabsTrigger value='system'>{t('application_tab_system')}</TabsTrigger>
              </TabsList>
              <TabsContent value='search' className='space-y-6'>
                <div className='space-y-2'>
                  <Label htmlFor='default-period'>{t('default_search_period')}</Label>
                  <Select
                    value={settings.tender_default_period}
                    onValueChange={(value) => setSettings((current) => ({
                      ...current,
                      tender_default_period: value,
                    }))}
                    disabled={loading}
                  >
                    <SelectTrigger id='default-period' className='max-w-sm'>
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      <SelectItem value='last7'>{t('period_last7')}</SelectItem>
                      <SelectItem value='week'>{t('period_week')}</SelectItem>
                      <SelectItem value='month'>{t('period_month')}</SelectItem>
                      <SelectItem value='year'>{t('period_year')}</SelectItem>
                      <SelectItem value='all'>{t('period_all')}</SelectItem>
                    </SelectContent>
                  </Select>
                </div>
                <div className='space-y-2'>
                  <Label htmlFor='default-amount'>{t('default_max_amount')}</Label>
                  <Input
                    id='default-amount'
                    type='number'
                    min='0'
                    value={settings.tender_default_max_amount}
                    onChange={(event) => setSettings((current) => ({
                      ...current,
                      tender_default_max_amount: Number(event.target.value),
                    }))}
                    className='max-w-sm'
                    disabled={loading}
                  />
                </div>
              </TabsContent>
              <TabsContent value='sources' className='space-y-6'>
                <div className='space-y-4'>
                  <div>
                    <h3 className='font-medium'>{t('tender_data_sources')}</h3>
                    <p className='text-sm text-muted-foreground'>{t('tender_data_sources_description')}</p>
                  </div>
                  {[
                    ['placsp', t('source_placsp')],
                    ['aggregated', t('source_aggregated')],
                  ].map(([source, label]) => (
                    <div key={source} className='flex items-center justify-between gap-4'>
                      <Label htmlFor={`source-${source}`}>{label}</Label>
                      <Switch
                        id={`source-${source}`}
                        checked={settings.enabled_tender_sources.includes(source)}
                        onCheckedChange={(enabled) => toggleSource(source, enabled)}
                        disabled={loading}
                      />
                    </div>
                  ))}
                </div>
              </TabsContent>
              <TabsContent value='system' className='space-y-4'>
                <div className='rounded-md border p-4'>
                  <h3 className='font-medium'>{t('application_global_behavior')}</h3>
                  <p className='mt-2 text-sm text-muted-foreground'>
                    {t('application_global_behavior_description')}
                  </p>
                </div>
              </TabsContent>
            </Tabs>
            <Button type='submit' disabled={loading || saving}>
              {saving ? t('saving') : t('save_changes')}
            </Button>
          </form>
        )}
      </ContentSection>
    </SettingLayout>
  )
}
