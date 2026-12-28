import { beforeEach, describe, expect, it } from 'vitest';
import { useWeatherStore } from '../useWeatherStore';

describe('useWeatherStore state transitions', () => {
  beforeEach(() => {
    useWeatherStore.setState({
      unit: 'metric',
      lang: 'en',
      theme: 'dark',
      experienceMode: 'pro',
      activeView: 'cockpit',
      searchOpen: false,
    });
  });

  it('updates unit, language, theme, and experience mode cleanly', () => {
    const store = useWeatherStore.getState();
    store.setUnit('imperial');
    store.setLang('zh');
    store.toggleTheme();
    store.setExperienceMode('simple');

    const next = useWeatherStore.getState();
    expect(next.unit).toBe('imperial');
    expect(next.lang).toBe('zh');
    expect(next.theme).toBe('light');
    expect(next.experienceMode).toBe('simple');
  });

  it('switches active views and search modal state', () => {
    const store = useWeatherStore.getState();
    store.setActiveView('pro');
    store.setSearchOpen(true);

    const next = useWeatherStore.getState();
    expect(next.activeView).toBe('pro');
    expect(next.searchOpen).toBe(true);
  });
});
