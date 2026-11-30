import React from 'react'
import { Link } from 'react-router-dom'
import { X } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { ScrollArea } from '@/components/ui/scroll-area'
import NotificationCardList from '@/components/notification/notification-card-list'
import { useI18n } from '@/i18n/context'

interface NotificationSlideoutProps {
  isOpen: boolean;
  onClose: () => void;
}

const NotificationSlideout: React.FC<NotificationSlideoutProps> = ({ isOpen, onClose }) => {
  const { t } = useI18n()
  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 overflow-hidden">
      <div 
        className="absolute inset-0 bg-black/50 backdrop-blur-sm transition-opacity"
        onClick={onClose}
      />
      <div className="absolute right-0 top-0 h-full w-full max-w-sm bg-background shadow-xl">
        <div className="flex h-full flex-col">
          <div className="flex items-center justify-between border-b p-4">
            <h2 className="text-lg font-semibold">{t('tenders.alerts')}</h2>
            <Button variant="ghost" size="icon" onClick={onClose} aria-label={t('close')}>
              <X className="h-5 w-5" />
            </Button>
          </div>
          
          <ScrollArea className="flex-1 p-4">
            <NotificationCardList />
          </ScrollArea>
          <div className="border-t p-3">
            <Button asChild variant="outline" className="w-full" onClick={onClose}>
              <Link to="/admin/notifications">{t('tenders.view_all_alerts')}</Link>
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
};

export default NotificationSlideout;
