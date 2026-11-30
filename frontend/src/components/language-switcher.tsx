import { Check } from 'lucide-react'
import { Button } from '@/components/ui/button'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import { useI18n, type Language } from '@/i18n/context'

const languageOptions: { value: Language; label: string }[] = [
  { value: 'es', label: 'Español' },
  { value: 'en', label: 'English' },
]

export function LanguageSwitcher() {
  const { currentLang, changeLanguage, t } = useI18n()
  const current = languageOptions.find((option) => option.value === currentLang) ?? languageOptions[0]

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="ghost" size="sm" className="h-8 px-2.5" aria-label={t('tenders.language')}>
          <span>{current.value.toUpperCase()}</span>
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-36">
        {languageOptions.map((option) => (
          <DropdownMenuItem
            key={option.value}
            onSelect={() => changeLanguage(option.value)}
            className="gap-2"
          >
            <span className="flex-1">{option.label}</span>
            {option.value === currentLang && <Check className="size-4 text-primary" />}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
