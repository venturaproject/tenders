import { Check, ShieldCheck } from 'lucide-react'
import { UserAuthForm } from '@/pages/auth/sign-in/components/user-auth-form'
import { useI18n } from '@/i18n/context'
import { APP_NAME } from '@/config/env'
import { useSearchParams } from 'react-router-dom'
import './tenders-login.css'

export default function TendersLoginPage() {
  const { t, currentLang, changeLanguage } = useI18n()
  const [searchParams] = useSearchParams()
  const redirectTo = searchParams.get('next') ?? undefined

  return (
    <main className="auth-shell">
      <section className="auth-brand-panel">
        <a href="/login" className="auth-brand-lockup" aria-label={APP_NAME}>
          <span className="brand-icon"><img src="/favicon.svg" alt="" /></span>
        </a>
        <div className="auth-brand-center">
          <div className="auth-symbol"><img src="/favicon.svg" alt="" /></div>
          <p className="auth-eyebrow">{t('tenders.auth_eyebrow')}</p>
          <h1>{t('tenders.auth_headline')}</h1>
          <p className="auth-brand-description">{t('tenders.auth_description')}</p>
          <ul className="auth-points">
            {[t('tenders.auth_feature_search'), t('tenders.auth_feature_sources'), t('tenders.auth_feature_analysis')].map((feature) => (
              <li key={feature}><Check size={15} />{feature}</li>
            ))}
          </ul>
          <div className="auth-secure-note"><ShieldCheck size={14} />{t('tenders.auth_secure')}</div>
        </div>
        <small className="auth-copyright">© {new Date().getFullYear()} {APP_NAME}</small>
        <div className="auth-orbit orbit-one" />
        <div className="auth-orbit orbit-two" />
      </section>

      <section className="auth-form-side">
        <div className="auth-language">
          <span className="auth-welcome">{t('tenders.auth_welcome', { appName: APP_NAME })}</span>
          <div className="language-switcher" role="group" aria-label={t('tenders.language')}>
            {(['es', 'en'] as const).map((lang) => (
              <button key={lang} type="button" aria-pressed={currentLang === lang} className={currentLang === lang ? 'selected' : ''} onClick={() => changeLanguage(lang)}>
                {lang.toUpperCase()}
              </button>
            ))}
          </div>
        </div>
        <div className="auth-card">
          <div className="auth-title">
            <img className="auth-mobile-mark" src="/favicon.svg" alt="" />
            <h2>{t('tenders.login_heading')}</h2>
            <p>{t('tenders.auth_login_description')}</p>
          </div>
          <UserAuthForm canResetPassword={false} className="tenders-auth-form" redirectTo={redirectTo} />
          <p className="auth-card-footer">{t('tenders.auth_footer')}</p>
        </div>
      </section>
    </main>
  )
}
