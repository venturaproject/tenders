import './index.css'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { Providers } from '@/providers'
import { createAppRouter } from '@/lib/router'
import { guestRoutes, privateRoutes } from '@/app-routes'
import { APP_NAME, applyRuntimeConfig } from '@/config/env'

const router = createAppRouter({ guestRoutes, privateRoutes, homePath: '/admin', loginPath: '/login' })

async function startApp() {
  try {
    const response = await fetch('/api/v1/config')
    if (response.ok) applyRuntimeConfig(await response.json())
  } catch {
    // Use the Vite APP_NAME fallback while the API is unavailable.
  }
  document.title = APP_NAME
  createRoot(document.getElementById('app')!).render(
    <StrictMode>
      <Providers>
        <RouterProvider router={router} />
      </Providers>
    </StrictMode>,
  )
}

void startApp()
