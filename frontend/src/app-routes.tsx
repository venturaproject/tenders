import type { RouteObject } from 'react-router-dom'
import { lazy, Suspense, type ReactNode } from 'react'

import { AuthenticatedLayout } from '@/layouts'
import { useI18n } from '@/i18n/context'

const UsersRoute = lazy(() => import('@/routes/users-route'))
const RolesRoute = lazy(() => import('@/routes/roles-route'))
const PermissionsRoute = lazy(() => import('@/routes/permissions-route'))
const SettingsRoute = lazy(() => import('@/routes/settings-route'))
const TendersDashboard = lazy(() => import('@/pages/tenders-dashboard'))
const TendersLoginPage = lazy(() => import('@/pages/tenders-login'))
const McpConsentPage = lazy(() => import('@/pages/mcp-consent'))
const SavedSearchesPage = lazy(() => import('@/pages/saved-searches'))
const TendersHome = lazy(() => import('@/pages/tenders-home'))
const NotificationsPage = lazy(() => import('@/pages/tenders-notifications'))
const TenderSyncHistoryPage = lazy(() => import('@/pages/tender-sync-history'))

function RouteLoading() {
  return <div className="flex min-h-48 items-center justify-center text-sm text-muted-foreground">Loading…</div>
}

function withRouteLoading(element: ReactNode) {
  return <Suspense fallback={<RouteLoading />}>{element}</Suspense>
}

function TendersWorkspace() {
  const { t } = useI18n()
  return <AuthenticatedLayout title={t('tenders.title')}><Suspense fallback={<RouteLoading />}><TendersDashboard /></Suspense></AuthenticatedLayout>
}

function TendersHomeRoute() {
  const { t } = useI18n()
  return <AuthenticatedLayout title={t('tenders.nav_home')}><Suspense fallback={<RouteLoading />}><TendersHome /></Suspense></AuthenticatedLayout>
}

function SavedSearchesRoute() {
  const { t } = useI18n()
  return <AuthenticatedLayout title={t('tenders.nav_saved')}><Suspense fallback={<RouteLoading />}><SavedSearchesPage /></Suspense></AuthenticatedLayout>
}

function NotificationsRoute() {
  const { t } = useI18n()
  return <AuthenticatedLayout title={t('tenders.alerts')}><Suspense fallback={<RouteLoading />}><NotificationsPage /></Suspense></AuthenticatedLayout>
}

function TenderSyncRoute() {
  const { t } = useI18n()
  return <AuthenticatedLayout title={t('tenders.sync_history')}><Suspense fallback={<RouteLoading />}><TenderSyncHistoryPage /></Suspense></AuthenticatedLayout>
}

// ── Guest routes (unauthenticated only) ───────────────────────────────────────

export const guestRoutes: RouteObject[] = [
  { path: '/login', element: <Suspense fallback={<RouteLoading />}><TendersLoginPage /></Suspense> },
]

// ── Private routes (authenticated only) ──────────────────────────────────────

export const privateRoutes: RouteObject[] = [
  { path: '/oauth/consent', element: <Suspense fallback={<RouteLoading />}><McpConsentPage /></Suspense> },
  { path: '/admin', element: <TendersHomeRoute /> },
  { path: '/admin/tenders', element: <TendersWorkspace /> },
  { path: '/admin/saved-searches', element: <SavedSearchesRoute /> },
  { path: '/admin/notifications', element: <NotificationsRoute /> },
  { path: '/admin/tender-sync', element: <TenderSyncRoute /> },

  { path: '/admin/users', element: withRouteLoading(<UsersRoute />) },
  { path: '/admin/users/create', element: withRouteLoading(<UsersRoute />) },
  { path: '/admin/users/:id', element: withRouteLoading(<UsersRoute />) },
  { path: '/admin/users/:id/edit', element: withRouteLoading(<UsersRoute />) },

  { path: '/admin/roles', element: withRouteLoading(<RolesRoute />) },
  { path: '/admin/roles/create', element: withRouteLoading(<RolesRoute />) },
  { path: '/admin/roles/:id/edit', element: withRouteLoading(<RolesRoute />) },

  { path: '/admin/permissions', element: withRouteLoading(<PermissionsRoute />) },
  { path: '/admin/permissions/create', element: withRouteLoading(<PermissionsRoute />) },
  { path: '/admin/permissions/:id/edit', element: withRouteLoading(<PermissionsRoute />) },

  { path: '/admin/settings', element: withRouteLoading(<SettingsRoute />) },
  { path: '/admin/settings/:section', element: withRouteLoading(<SettingsRoute />) },
]
