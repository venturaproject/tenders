import * as React from 'react'
import {
  SidebarMenu,
  SidebarMenuItem,
  useSidebar,
} from '@/components/ui/sidebar'

export function TeamSwitcher({
  teams,
}: {
  teams: {
    name: string
    logo: React.ElementType
    plan: string
  }[]
}) {
  const { isMobile, state } = useSidebar()
  const activeTeam = teams[0]
  const isCollapsed = state === 'collapsed' && !isMobile

  return (
    <SidebarMenu>
      <SidebarMenuItem className={`px-2 py-3 ${isCollapsed ? 'flex justify-center' : ''}`}>
        <div className={`flex min-h-12 items-center ${isCollapsed ? 'justify-center' : 'gap-3'}`}>
          {React.createElement(activeTeam.logo, {
            className: 'h-12 w-12 shrink-0',
            isCollapsed,
          })}
          {!isCollapsed && (
            <div className="min-w-0 leading-none">
              <div className="truncate text-lg font-bold uppercase tracking-tight text-sidebar-foreground">
                {activeTeam.name.toLocaleUpperCase()}
                <span className="text-emerald-600">.</span>
              </div>
              <div className="mt-1.5 truncate text-[10px] font-semibold uppercase tracking-[0.12em] text-muted-foreground">
                {activeTeam.plan.toLocaleUpperCase()}
              </div>
            </div>
          )}
        </div>
      </SidebarMenuItem>
    </SidebarMenu>
  )
}
