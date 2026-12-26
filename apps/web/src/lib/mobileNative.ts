import { isNativeMobile } from './platform';

export async function hapticLight(): Promise<void> {
  if (!isNativeMobile()) return;
  try {
    const { impactFeedback } = await import('@tauri-apps/plugin-haptics');
    await impactFeedback('light');
  } catch {
    // silently ignore on unsupported runtimes
  }
}

export async function hapticSelection(): Promise<void> {
  if (!isNativeMobile()) return;
  try {
    const { selectionFeedback } = await import('@tauri-apps/plugin-haptics');
    await selectionFeedback();
  } catch {
    // silently ignore on unsupported runtimes
  }
}

export async function getCurrentCoordinates(): Promise<{ latitude: number; longitude: number }> {
  if (isNativeMobile()) {
    const geo = await import('@tauri-apps/plugin-geolocation');
    let perms = await geo.checkPermissions();
    if (perms.location !== 'granted') {
      perms = await geo.requestPermissions(['location']);
    }
    if (perms.location !== 'granted') {
      const err = new Error('PERMISSION_DENIED') as Error & { code?: number };
      err.code = 1;
      throw err;
    }
    const pos = await geo.getCurrentPosition({
      enableHighAccuracy: false,
      timeout: 10000,
      maximumAge: 60000,
    });
    return { latitude: pos.coords.latitude, longitude: pos.coords.longitude };
  }

  return new Promise<{ latitude: number; longitude: number }>((resolve, reject) => {
    if (typeof navigator === 'undefined' || !('geolocation' in navigator)) {
      reject(new Error('GEOLOCATION_UNAVAILABLE'));
      return;
    }
    navigator.geolocation.getCurrentPosition(
      (pos) => resolve({ latitude: pos.coords.latitude, longitude: pos.coords.longitude }),
      (err) => reject(err),
      { timeout: 8000, enableHighAccuracy: false }
    );
  });
}
