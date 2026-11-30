import axios from 'axios'
import type { AuthUser } from './auth'

// ── Types ─────────────────────────────────────────────────────────────────────

export interface SessionData {
  user: AuthUser
  permissions: string[]
  roles: string[]
}

export interface AuthAdapter {
  /** Called before protected requests to attach headers (e.g. CSRF token). */
  getRequestHeaders(): Record<string, string>
  /** Perform login; returns session data on success, throws on failure. */
  login(credentials: Record<string, unknown>): Promise<SessionData>
  /** Perform logout. */
  logout(): Promise<void>
  /** Fetch the current session from the backend. Returns null if unauthenticated. */
  fetchSession(): Promise<SessionData | null>
  /** Attempt to refresh the access token. Returns true if successful. */
  refresh(): Promise<boolean>
  /** Called when the session cannot be recovered (e.g. redirect to /login). */
  onUnauthorized(): void
}

// ── Default implementation: Rust API + server-managed HttpOnly session ────────

interface SessionCookieAdapterConfig {
  loginUrl: string
  logoutUrl: string
  meUrl: string
  refreshUrl: string
  /** Redirect path after an unrecoverable 401. Defaults to '/login'. */
  unauthorizedRedirect?: string
}

// Credentials are sent as HttpOnly cookies; session tokens never enter JS storage.
const _http = axios.create({ withCredentials: true, headers: { 'Content-Type': 'application/json' } })

export class HttpOnlySessionAdapter implements AuthAdapter {
  private readonly cfg: SessionCookieAdapterConfig

  constructor(cfg: SessionCookieAdapterConfig) {
    this.cfg = cfg
  }

  getRequestHeaders(): Record<string, string> {
    return {}
  }

  async login(credentials: Record<string, unknown>): Promise<SessionData> {
    const { data } = await _http.post(this.cfg.loginUrl, credentials)
    const user: AuthUser = data.user ?? data
    return { user, permissions: user.permissions ?? [], roles: user.roles ?? [] }
  }

  async logout(): Promise<void> {
    await _http.post(this.cfg.logoutUrl).catch(() => {})
  }

  async fetchSession(): Promise<SessionData | null> {
    try {
      const { data } = await _http.get(this.cfg.meUrl)
      const user: AuthUser = data.user ?? data
      return { user, permissions: user.permissions ?? [], roles: user.roles ?? [] }
    } catch {
      return null
    }
  }

  async refresh(): Promise<boolean> {
    try {
      await _http.post(this.cfg.refreshUrl)
      return true
    } catch {
      return false
    }
  }

  onUnauthorized(): void {
    window.location.href = this.cfg.unauthorizedRedirect ?? '/login'
  }
}

// ── Singleton ─────────────────────────────────────────────────────────────────

let _adapter: AuthAdapter = new HttpOnlySessionAdapter({
  loginUrl:    '/api/v1/auth/login',
  logoutUrl:   '/api/v1/auth/logout',
  meUrl:       '/api/v1/auth/me',
  refreshUrl:  '/api/v1/auth/refresh',
})

export const getAuthAdapter = (): AuthAdapter => _adapter

/** Call this once (e.g. in main.tsx) to swap the default adapter. */
export const setAuthAdapter = (adapter: AuthAdapter): void => {
  _adapter = adapter
}
