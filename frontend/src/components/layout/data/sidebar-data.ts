import {
  IconChecklist,
  IconLayoutDashboard,
  IconSettings,
  IconUsers,
  IconUpload,
  IconSparkles,
} from '@tabler/icons-react'
import { type SidebarData } from '../types'
import BrandMark from '../brand-mark'
import { APP_NAME } from '@/config/env'

export const sidebarData: SidebarData = {
  teams: [
    {
      name: APP_NAME,
      logo: BrandMark,
      plan: 'Espacio de trabajo',
    },
  ],
  navGroups: [
    {
      title: 'General',
      items: [
        {
          title: 'Dashboard',
          url: '/admin',
          icon: IconLayoutDashboard,
        },
      ],
    },
    {
      title: 'Procesamiento',
      items: [
        {
          title: 'Procesar archivo',
          url: '/admin/process',
          icon: IconUpload,
          permission: 'files.process',
        },
        {
          title: 'Procesamientos',
          url: '/admin/jobs',
          icon: IconChecklist,
          permission: 'files.batch',
        },
        {
          title: 'Probar OCR / IA',
          url: '/admin/ocr',
          icon: IconSparkles,
          permission: 'files.process',
        },
      ],
    },
    {
      title: 'Control de Acceso',
      items: [
        {
          // Roles/Permisos are tabs within this page (AccessControlTabs).
          title: 'Usuarios',
          url: '/admin/users',
          icon: IconUsers,
          permission: ['users.view', 'roles.view', 'permissions.view'],
        },
      ],
    },
    {
      title: 'Otros',
      items: [
        {
          title: 'Configuración',
          url: '/admin/settings',
          icon: IconSettings,
        },
      ],
    },
  ],
}
