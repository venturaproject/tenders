import { HTMLAttributes } from 'react'
import { useForm } from 'react-hook-form'
import { zodResolver } from '@hookform/resolvers/zod'
import { z } from 'zod'
import { Link, useNavigate } from 'react-router-dom'
import { cn } from '@/lib/utils'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { PasswordInput } from '@/components/password-input'
import { Checkbox } from '@/components/ui/checkbox'
import { Label } from '@/components/ui/label'
import InputError from '@/components/InputError'
import { getAuthAdapter } from '@/lib/auth-adapter'
import { useAuthStore } from '@/lib/auth'
import { useI18n } from '@/i18n/context'

const schema = (t: (key: string) => string) => z.object({
  login: z.string().min(1, t('tenders.login_required')),
  password: z.string().min(1, t('tenders.password_required')),
  remember: z.boolean(),
})
type FormData = { login: string; password: string; remember: boolean }

type UserAuthFormProps = HTMLAttributes<HTMLDivElement> & {
  status?: string
  canResetPassword?: boolean
  redirectTo?: string
}

export function UserAuthForm({ className, status, canResetPassword = true, redirectTo, ...props }: UserAuthFormProps) {
  const navigate = useNavigate()
  const { t } = useI18n()
  const setAuth = useAuthStore((s) => s.setAuth)

  const { register, handleSubmit, formState: { errors, isSubmitting }, setError, watch, setValue } =
    useForm<FormData>({ resolver: zodResolver(schema(t)), defaultValues: { login: '', password: '', remember: false } })

  const onSubmit = async (data: FormData) => {
    try {
      const session = await getAuthAdapter().login(data)
      setAuth(session.user, session.permissions, session.roles)
      if (redirectTo?.startsWith('/api/oauth/') && !redirectTo.startsWith('//')) {
        window.location.assign(redirectTo)
      } else {
        navigate('/admin')
      }
    } catch (err) {
      const message =
        (err as { response?: { data?: { message?: string } } }).response?.data?.message ??
        t('tenders.invalid_credentials')
      setError('login', { message })
    }
  }

  return (
    <div className={cn('grid gap-6', className)} {...props}>
      {status && <div className="text-sm font-medium text-green-600">{status}</div>}

      <form onSubmit={handleSubmit(onSubmit)} noValidate>
        <div className='grid gap-2'>
          <div className='space-y-1'>
            <Label htmlFor="login">{t('tenders.login_label')}</Label>
            <Input
              id="login"
              type="text"
              placeholder={t('tenders.login_placeholder')}
              autoComplete="username"
              {...register('login')}
            />
            <InputError message={errors.login?.message} className="mt-2" />
          </div>

          <div className='space-y-1'>
            <div className='flex items-center justify-between'>
              <Label htmlFor="password">{t('password')}</Label>
              {canResetPassword && (
                <Link
                  to='/forgot-password'
                  className='text-sm font-medium text-muted-foreground hover:opacity-75'
                  tabIndex={1}
                >
                  {t('tenders.forgot_password')}
                </Link>
              )}
            </div>
            <PasswordInput
              id="password"
              placeholder='********'
              autoComplete="current-password"
              {...register('password')}
            />
            <InputError message={errors.password?.message} className="mt-2" />
          </div>

          <div className="flex flex-row items-center space-x-2 space-y-0 mt-2">
            <Checkbox
              id="remember"
              checked={watch('remember')}
              onCheckedChange={(checked) => setValue('remember', !!checked)}
            />
            <label htmlFor="remember" className="text-sm font-normal text-muted-foreground">
              {t('tenders.remember_me')}
            </label>
          </div>

          <Button type="submit" className='mt-4' disabled={isSubmitting}>
            {isSubmitting ? t('tenders.logging_in') : t('tenders.login_action')}
          </Button>
        </div>
      </form>
    </div>
  )
}
