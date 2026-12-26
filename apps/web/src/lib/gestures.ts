import React, { useEffect, useRef, useState } from 'react';
import { hapticLight } from './mobileNative';

export function useSwipeToDismiss(onDismiss: () => void, threshold = 90) {
  const startYRef = useRef<number | null>(null);
  const draggingRef = useRef(false);
  const [offsetY, setOffsetY] = useState(0);
  const [dragging, setDragging] = useState(false);

  const onTouchStart = (e: React.TouchEvent<HTMLElement>) => {
    const el = e.currentTarget;
    if (el.scrollTop > 0) {
      startYRef.current = null;
      return;
    }
    startYRef.current = e.touches[0].clientY;
    draggingRef.current = false;
  };

  const onTouchMove = (e: React.TouchEvent<HTMLElement>) => {
    if (startYRef.current === null) return;
    const el = e.currentTarget;
    if (el.scrollTop > 0) {
      startYRef.current = null;
      setOffsetY(0);
      setDragging(false);
      return;
    }
    const dy = e.touches[0].clientY - startYRef.current;
    if (dy > 0) {
      draggingRef.current = true;
      setDragging(true);
      setOffsetY(dy);
    } else if (draggingRef.current) {
      setOffsetY(0);
    }
  };

  const onTouchEnd = () => {
    if (startYRef.current !== null && draggingRef.current && offsetY > threshold) {
      setOffsetY(0);
      setDragging(false);
      startYRef.current = null;
      draggingRef.current = false;
      onDismiss();
      return;
    }
    startYRef.current = null;
    draggingRef.current = false;
    setDragging(false);
    setOffsetY(0);
  };

  const style: React.CSSProperties = {
    transform: offsetY > 0 ? `translateY(${offsetY}px)` : undefined,
    transition: dragging ? 'none' : 'transform 220ms cubic-bezier(0.22, 1, 0.36, 1)',
  };

  return {
    handlers: {
      onTouchStart,
      onTouchMove,
      onTouchEnd,
      onTouchCancel: onTouchEnd,
    },
    style,
  };
}

export function useHorizontalSwipe({
  onLeft,
  onRight,
  threshold = 60,
}: {
  onLeft?: () => void;
  onRight?: () => void;
  threshold?: number;
}) {
  const startRef = useRef<{ x: number; y: number } | null>(null);

  const onTouchStart = (e: React.TouchEvent<HTMLElement>) => {
    if (e.touches.length !== 1) return;
    startRef.current = { x: e.touches[0].clientX, y: e.touches[0].clientY };
  };

  const onTouchEnd = (e: React.TouchEvent<HTMLElement>) => {
    const start = startRef.current;
    startRef.current = null;
    if (!start || e.changedTouches.length === 0) return;
    const dx = e.changedTouches[0].clientX - start.x;
    const dy = e.changedTouches[0].clientY - start.y;
    if (Math.abs(dx) > threshold && Math.abs(dx) > 1.5 * Math.abs(dy)) {
      if (dx < 0) onLeft?.();
      else onRight?.();
    }
  };

  return { onTouchStart, onTouchEnd };
}

export function usePullToRefresh(onRefresh: () => Promise<void>, enabled: boolean) {
  const [pull, setPull] = useState(0);
  const [refreshing, setRefreshing] = useState(false);
  const startYRef = useRef<number | null>(null);
  const pullRef = useRef(0);
  const refreshingRef = useRef(false);
  const onRefreshRef = useRef(onRefresh);

  useEffect(() => {
    onRefreshRef.current = onRefresh;
  }, [onRefresh]);

  useEffect(() => {
    if (!enabled || typeof window === 'undefined') {
      setPull(0);
      return;
    }

    const onTouchStart = (e: TouchEvent) => {
      if (refreshingRef.current || window.scrollY > 0 || e.touches.length !== 1) {
        startYRef.current = null;
        return;
      }
      // Do not hijack gestures starting inside horizontally scrollable containers or modals
      const target = e.target as HTMLElement | null;
      if (target?.closest('[role="dialog"], .maplibregl-map')) {
        startYRef.current = null;
        return;
      }
      startYRef.current = e.touches[0].clientY;
    };

    const onTouchMove = (e: TouchEvent) => {
      if (startYRef.current === null || refreshingRef.current) return;
      if (window.scrollY > 0) {
        startYRef.current = null;
        pullRef.current = 0;
        setPull(0);
        return;
      }
      const dy = e.touches[0].clientY - startYRef.current;
      if (dy > 0) {
        const next = Math.min(dy * 0.5, 110);
        pullRef.current = next;
        setPull(next);
      } else if (pullRef.current > 0) {
        pullRef.current = 0;
        setPull(0);
      }
    };

    const onTouchEnd = () => {
      if (startYRef.current === null) return;
      startYRef.current = null;
      const currentPull = pullRef.current;
      if (currentPull >= 72 && !refreshingRef.current) {
        refreshingRef.current = true;
        setRefreshing(true);
        setPull(60);
        hapticLight();
        Promise.resolve(onRefreshRef.current())
          .catch(() => {})
          .finally(() => {
            refreshingRef.current = false;
            pullRef.current = 0;
            setRefreshing(false);
            setPull(0);
          });
      } else {
        pullRef.current = 0;
        setPull(0);
      }
    };

    window.addEventListener('touchstart', onTouchStart, { passive: true });
    window.addEventListener('touchmove', onTouchMove, { passive: true });
    window.addEventListener('touchend', onTouchEnd, { passive: true });
    window.addEventListener('touchcancel', onTouchEnd, { passive: true });
    return () => {
      window.removeEventListener('touchstart', onTouchStart);
      window.removeEventListener('touchmove', onTouchMove);
      window.removeEventListener('touchend', onTouchEnd);
      window.removeEventListener('touchcancel', onTouchEnd);
    };
  }, [enabled]);

  return { pull, refreshing };
}
