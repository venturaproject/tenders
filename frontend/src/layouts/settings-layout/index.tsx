import {AppSidebar} from "@/components/layout/app-sidebar"
import {Header} from '@/components/layout/header'
import {ProfileDropdown} from '@/components/profile-dropdown'
import {Search} from '@/components/search'
import NotificationButton from '@/components/notification/notification-button';

import {
  SidebarInset,
  SidebarProvider,
} from "@/components/ui/sidebar"

import {ThemeSwitch} from "@/components/theme-switch"
import {Separator} from "@/components/ui/separator";
import SidebarNav from "./components/sidebar-nav";
import {Main} from "@/components/layout";
import {
  IconBrowserCheck,
  IconNotification,
  IconPalette,
  IconUser,
  IconAdjustments,
} from "@tabler/icons-react";
import { useI18n } from "@/i18n/context"
import { useAuthStore } from "@/lib/auth"
import type { ReactNode } from "react"
import { AppBreadcrumb } from "@/components/layout/app-breadcrumb"
import { LanguageSwitcher } from "@/components/language-switcher"

export function SettingLayout({ children }: { children?: ReactNode; title?: string }) {
  const { t } = useI18n()
  const isAdmin = useAuthStore(
    (state) => state.user?.role === 'admin' || state.roles.includes('admin'),
  )

  const sidebarNavItems = [
    {
      title: t('profile'),
      icon: <IconUser size={18}/>,
      href: '/admin/settings',
    },
    {
      title: t('appearance'),
      icon: <IconPalette size={18}/>,
      href: '/admin/settings/appearance',
    },
    {
      title: t('notifications'),
      icon: <IconNotification size={18}/>,
      href: '/admin/settings/notifications',
    },
    {
      title: t('display'),
      icon: <IconBrowserCheck size={18}/>,
      href: '/admin/settings/display',
    },
    ...(isAdmin ? [{
      title: t('application_settings'),
      icon: <IconAdjustments size={18}/>,
      href: '/admin/settings/application',
    }] : []),
  ]

  return (
    <>
      <SidebarProvider>
        <AppSidebar/>
        <SidebarInset>
          <Header>
            <AppBreadcrumb />
            <div className='ml-auto flex items-center space-x-4'>
              <Search/>
              <NotificationButton/>
              <ThemeSwitch/>
              <LanguageSwitcher />
              <ProfileDropdown/>
            </div>
          </Header>

          <Main fixed>
            <div className='space-y-0.5'>
              <h1 className='text-2xl font-bold tracking-tight md:text-3xl'>
                {t('settings')}
              </h1>
              <p className='text-muted-foreground'>
                {t('settings_description')}
              </p>
            </div>
            <Separator className='my-4 lg:my-6'/>
            <div
              className='flex flex-1 flex-col space-y-2 md:space-y-2 overflow-hidden lg:flex-row lg:space-x-12 lg:space-y-0'>
              <aside className='top-0 lg:sticky lg:w-1/5'>
                <SidebarNav items={sidebarNavItems}/>
              </aside>
              <div className='flex w-full p-1 pr-4 overflow-y-hidden'>
                {children}
              </div>
            </div>
          </Main>
        </SidebarInset>
      </SidebarProvider>
    </>
  )
}
