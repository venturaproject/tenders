import { SettingLayout } from '@/layouts'
import ContentSection from '../components/content-section'
import ProfileForm from './profile-form'
import { useI18n } from '@/i18n/context'
import { useAuthStore } from '@/lib/auth'
import { Badge } from '@/components/ui/badge'
import { IconShield } from '@tabler/icons-react'
import { useQuery } from '@tanstack/react-query'
import { permissionsApi } from '@/services/permissions-api'

export default function SettingsProfile() {
  const { t } = useI18n()
  const { roles, permissions } = useAuthStore()
  const hasAllPermissions = permissions.includes('*')
  const { data: permissionCatalog = [] } = useQuery({
    queryKey: ['permissions', 'all'],
    queryFn: () => permissionsApi.all({ per_page: 1000 }) as Promise<Array<{ name: string }>>,
    enabled: hasAllPermissions,
  })
  const visiblePermissions = hasAllPermissions
    ? permissionCatalog.map((permission) => permission.name)
    : permissions.filter((permission) => permission !== '*')
  const groupedPermissions = visiblePermissions.reduce<Record<string, string[]>>((groups, permission) => {
    const [group] = permission.split('.')
    groups[group] ??= []
    groups[group].push(permission)
    return groups
  }, {})

  return (
    <SettingLayout title={t('user_profile')}>
      <div className="flex w-full flex-col gap-8">
        <ContentSection
          title={t('profile')}
          desc={t('profile_description')}
        >
          <ProfileForm />
        </ContentSection>
        <ContentSection
          title={t('permissions')}
          desc={t('your_permissions_description')}
        >
          <div className="space-y-4">
            <div className="flex flex-wrap gap-2 pb-2">
              {roles.map((role) => (
                <Badge key={role} variant="secondary" className="text-xs">
                  <IconShield size={12} className="mr-1" />
                  {role}
                </Badge>
              ))}
            </div>
            {Object.keys(groupedPermissions).length === 0 ? (
              <p className="text-sm text-muted-foreground">{t('no_permissions')}</p>
            ) : (
              Object.entries(groupedPermissions).map(([group, actions]) => (
                <div key={group} className="rounded-md border">
                  <div className="border-b bg-muted/40 px-4 py-2">
                    <p className="text-sm font-semibold">{group.charAt(0).toUpperCase() + group.slice(1)}</p>
                  </div>
                  <div className="flex flex-wrap gap-2 px-4 py-3">
                    {actions.map((permission) => (
                      <Badge key={permission} variant="outline">
                        {permission.split('.').slice(1).join('.').replaceAll('_', ' ')}
                      </Badge>
                    ))}
                  </div>
                </div>
              ))
            )}
          </div>
        </ContentSection>
      </div>
    </SettingLayout>
  )
}
