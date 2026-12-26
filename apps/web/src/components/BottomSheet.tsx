import React, { useEffect } from 'react';
import { X } from 'lucide-react';
import { useSwipeToDismiss } from '../lib/gestures';

interface Props {
  open: boolean;
  onClose: () => void;
  title?: string;
  children: React.ReactNode;
}

export const BottomSheet: React.FC<Props> = ({ open, onClose, title, children }) => {
  const { handlers, style } = useSwipeToDismiss(onClose);

  useEffect(() => {
    if (!open) return;
    const prevOverflow = document.body.style.overflow;
    document.body.style.overflow = 'hidden';
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => {
      document.body.style.overflow = prevOverflow;
      window.removeEventListener('keydown', onKey);
    };
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 bg-black/55 backdrop-blur-xs flex items-end justify-center"
      onClick={onClose}
      role="dialog"
      aria-modal="true"
    >
      <div
        className="w-full max-w-lg max-h-[88vh] overflow-y-auto rounded-t-3xl glass-panel border-t border-slate-700/60 pb-[max(1rem,env(safe-area-inset-bottom))] px-5 pt-2.5 shadow-2xl"
        style={style}
        onClick={(e) => e.stopPropagation()}
        {...handlers}
      >
        {/* Drag handle */}
        <div className="flex justify-center pb-3 pt-0.5">
          <div className="w-10 h-1 rounded-full bg-slate-500/50" />
        </div>

        {title && (
          <div className="flex items-center justify-between pb-3 mb-3 border-b border-slate-700/35">
            <h3 className="text-base font-semibold">{title}</h3>
            <button
              onClick={onClose}
              aria-label="Close"
              className="p-1.5 rounded-xl text-slate-400 hover:bg-slate-700/40 cursor-pointer"
            >
              <X className="w-4 h-4" />
            </button>
          </div>
        )}

        {children}
      </div>
    </div>
  );
};
