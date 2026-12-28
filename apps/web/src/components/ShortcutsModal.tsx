import React from 'react';
import { Keyboard, X } from 'lucide-react';
import { isMacOS } from '../lib/platform';
import type { Lang } from '../lib/types';

interface ShortcutsModalProps {
  open: boolean;
  lang: Lang;
  onClose: () => void;
}

export const ShortcutsModal: React.FC<ShortcutsModalProps> = ({ open, lang, onClose }) => {
  if (!open) return null;

  const mac = isMacOS();
  const rows = [
    {
      keys: mac ? '⌘K' : 'Ctrl+K',
      label: lang === 'zh' ? '打开全球城市搜索' : 'Open global city search',
    },
    {
      keys: '1 – 7',
      label:
        lang === 'zh'
          ? '切换视图（总览 / 雷达 / 对比 / 回测 / 出行 / 实验室 / 设置）'
          : 'Switch view (Cockpit / Radar / Compare / Backtest / Trip / Pro Lab / Settings)',
    },
    {
      keys: 'R',
      label: lang === 'zh' ? '强制刷新当前城市多源预报' : 'Force refresh active city forecast',
    },
    {
      keys: '?',
      label: lang === 'zh' ? '打开 / 关闭快捷键面板' : 'Toggle keyboard shortcuts help',
    },
    {
      keys: 'Esc',
      label: lang === 'zh' ? '关闭弹窗与抽屉' : 'Close open modal or drawer',
    },
    {
      keys: mac ? '⌘⇧W' : 'Ctrl+Shift+W',
      label: lang === 'zh' ? '桌面端全局唤起 / 隐藏窗口' : 'Global show / hide window (Desktop)',
    },
  ];

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/70 backdrop-blur-sm p-4"
      onClick={onClose}
      data-testid="shortcuts-modal"
    >
      <div
        className="w-full max-w-md glass-panel rounded-2xl border border-slate-700/60 shadow-2xl p-5 space-y-4"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Keyboard className="w-4 h-4 text-sky-400" />
            <h2 className="text-sm font-bold">
              {lang === 'zh' ? '键盘快捷键' : 'Keyboard Shortcuts'}
            </h2>
          </div>
          <button
            onClick={onClose}
            aria-label="Close"
            className="p-1 rounded-lg text-slate-400 hover:text-slate-100 hover:bg-slate-800/70 cursor-pointer"
          >
            <X className="w-4 h-4" />
          </button>
        </div>

        <div className="space-y-2 text-xs">
          {rows.map((r) => (
            <div
              key={r.keys}
              className="flex items-center justify-between gap-3 px-3 py-2 rounded-xl glass-card border border-slate-700/40"
            >
              <span className="text-slate-300">{r.label}</span>
              <kbd className="shrink-0 px-2 py-0.5 rounded-md bg-slate-900 border border-slate-700 font-mono text-[11px] text-sky-300">
                {r.keys}
              </kbd>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
};
