import { Link, useLocation } from 'react-router-dom'
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from '@/components/ui/breadcrumb'
import { useI18n } from '@/i18n/context'

type Crumb = { label: string; href?: string }

function capitalize(label: string) {
  return label ? label.charAt(0).toLocaleUpperCase() + label.slice(1) : label
}

export function AppBreadcrumb() {
  const { pathname } = useLocation()
  const { t } = useI18n()
  const path = pathname.replace(/\/+$/, '') || '/admin'
  const segments = path.split('/').filter(Boolean).slice(1)
  const crumbs: Crumb[] = [{ label: t('tenders.nav_home'), href: '/admin' }]

  if (segments[0] === 'settings') {
    crumbs.push({ label: t('settings'), href: '/admin/settings' })
    const section = segments[1]
    if (section) {
      const labels: Record<string, string> = {
        appearance: t('appearance'),
        notifications: t('notifications'),
        display: t('display'),
        account: t('account'),
        permissions: t('permissions'),
      }
      crumbs.push({ label: labels[section] ?? capitalize(section) })
    } else crumbs.push({ label: t('profile') })
  } else if (segments[0] === 'users') {
    crumbs.push({ label: t('users'), href: '/admin/users' })
    if (segments[1] === 'create') crumbs.push({ label: t('add_new_user') })
    else if (segments[1]) crumbs.push({ label: segments[2] === 'edit' ? t('edit_user') : t('user_details') })
  } else if (segments[0] === 'roles') {
    crumbs.push({ label: t('roles'), href: '/admin/roles' })
    if (segments[1] === 'create') crumbs.push({ label: t('create_role') })
    else if (segments[1]) crumbs.push({ label: t('edit_role') })
  } else if (segments[0] === 'permissions') {
    crumbs.push({ label: t('permissions'), href: '/admin/permissions' })
    if (segments[1] === 'create') crumbs.push({ label: t('create_permission') })
    else if (segments[1]) crumbs.push({ label: t('edit_permission') })
  } else if (segments.length) {
    const labels: Record<string, string> = {
      tenders: t('tenders.nav_search'),
      'saved-searches': t('tenders.nav_saved'),
      notifications: t('tenders.alerts'),
      'tender-sync': t('tenders.sync_history'),
    }
    crumbs.push({ label: labels[segments[0]] ?? capitalize(segments[0]) })
  }

  return (
    <Breadcrumb className="min-w-0">
      <BreadcrumbList className="flex-nowrap overflow-hidden text-sm">
        {crumbs.map((crumb, index) => {
          const current = index === crumbs.length - 1
          return (
            <BreadcrumbItem key={`${crumb.label}-${index}`} className="min-w-0">
              {index > 0 && <BreadcrumbSeparator />}
              {current || !crumb.href ? (
                <BreadcrumbPage className="truncate font-medium">{crumb.label}</BreadcrumbPage>
              ) : (
                <BreadcrumbLink asChild>
                  <Link to={crumb.href} className="truncate">{crumb.label}</Link>
                </BreadcrumbLink>
              )}
            </BreadcrumbItem>
          )
        })}
      </BreadcrumbList>
    </Breadcrumb>
  )
}
