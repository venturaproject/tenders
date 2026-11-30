import { IconBell, IconBookmark, IconDatabase, IconLayoutDashboard, IconSearch, IconSettings, IconUsers } from '@tabler/icons-react'
import { type SidebarData } from '../types'
import { useI18n } from '@/i18n/context'
import { APP_NAME } from '@/config/env'
import BrandMark from '../brand-mark'

export const DynamicSidebarData = () => {
  const { t } = useI18n()

  const sidebarData: SidebarData = {
    teams: [
      {
        name: APP_NAME,
        logo: BrandMark,
        plan: t('tenders.workspace'),
      },
    ],
    navGroups: [
      {
        title: t('general'),
        items: [
          {
            title: t('tenders.nav_home'),
            url: '/admin',
            icon: IconLayoutDashboard,
          },
          {
            title: t('tenders.nav_search'),
            url: '/admin/tenders',
            icon: IconSearch,
          },
          {
            title: t('tenders.nav_saved'),
            url: '/admin/saved-searches',
            icon: IconBookmark,
          },
          {
            title: t('tenders.alerts'),
            url: '/admin/notifications',
            icon: IconBell,
          },
        ],
      },
      {
        title: t('security'),
        items: [
          {
            // Roles and Permissions live as tabs inside this page
            // (see AccessControlTabs), not as separate nav entries.
            title: t('users'),
            url: '/admin/users',
            icon: IconUsers,
            permission: ['users.view', 'roles.view', 'permissions.view'],
          },
          {
            title: t('tenders.sync_history'),
            url: '/admin/tender-sync',
            icon: IconDatabase,
            permission: ['users.view'],
          },
        ],
      },
      {
        title: t('others'),
        items: [
          {
            title: t('configuration'),
            url: '/admin/settings',
            icon: IconSettings,
          },
        ],
      },
    ],
  };

  return sidebarData;
};
