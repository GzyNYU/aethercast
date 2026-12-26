export type RuntimeKind = 'desktop' | 'ios' | 'android' | 'web';

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function isMobileUA(): boolean {
  if (typeof navigator === 'undefined') return false;
  const ua = navigator.userAgent || '';
  if (/iPhone|iPad|iPod|Android/i.test(ua)) return true;
  // iPadOS 13+ reports MacIntel with touch points
  return navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1;
}

export function isNativeMobile(): boolean {
  return isTauri() && isMobileUA();
}

export function isMacDesktopShell(): boolean {
  return isTauri() && !isMobileUA();
}

export function runtimeKind(): RuntimeKind {
  if (!isTauri()) return 'web';
  if (!isMobileUA()) return 'desktop';
  const ua = typeof navigator !== 'undefined' ? navigator.userAgent || '' : '';
  return /Android/i.test(ua) ? 'android' : 'ios';
}

export function runtimeLabel(): string {
  switch (runtimeKind()) {
    case 'desktop':
      return 'Desktop';
    case 'ios':
      return 'iOS';
    case 'android':
      return 'Android';
    default:
      return 'Web';
  }
}

export function isTouchDevice(): boolean {
  if (typeof window === 'undefined') return false;
  return (
    (typeof navigator !== 'undefined' && navigator.maxTouchPoints > 0) ||
    window.matchMedia?.('(pointer: coarse)').matches === true
  );
}
