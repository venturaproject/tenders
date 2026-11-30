import { APP_NAME } from '@/config/env'

const BrandMark = ({ className = '', isCollapsed = false }) => {
  return (
    <img
      src="/favicon.svg"
      alt={APP_NAME}
      className={`${className || (isCollapsed ? 'h-9 w-9' : 'h-9 w-9')} rounded-lg`}
    />
  );
};

export default BrandMark;
