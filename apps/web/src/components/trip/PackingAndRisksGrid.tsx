import React from 'react';
import { AlertTriangle, ShieldCheck, Shirt } from 'lucide-react';
import type { Lang, PackingItem, TripRiskFlag } from '../../lib/types';

interface PackingAndRisksGridProps {
  packingChecklist: PackingItem[];
  riskFlags: TripRiskFlag[];
  lang: Lang;
  packingIcon: (cat: string) => React.ReactNode;
}

export const PackingAndRisksGrid: React.FC<PackingAndRisksGridProps> = ({
  packingChecklist,
  riskFlags,
  lang,
  packingIcon,
}) => (
  <div className="grid grid-cols-1 lg:grid-cols-2 gap-4">
    <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
      <h3 className="text-sm font-semibold flex items-center gap-2">
        <Shirt className="w-4 h-4 text-sky-400" />
        {lang === 'zh' ? '穿衣与随行装备清单' : 'Attire & Packing Checklist'}
      </h3>
      <div className="space-y-2.5">
        {packingChecklist.map((item, idx) => (
          <div
            key={`${item.category}-${idx}`}
            className="rounded-xl p-3 glass-card border border-slate-700/40 flex items-start gap-3"
          >
            <div className="mt-0.5">{packingIcon(item.category)}</div>
            <div className="flex-1 min-w-0 space-y-0.5">
              <div className="flex items-center gap-2 flex-wrap">
                <span className="text-xs font-semibold">
                  {lang === 'zh' ? item.title_zh : item.title_en}
                </span>
                <span
                  className={`text-[10px] px-1.5 py-0.5 rounded-full font-medium ${
                    item.priority === 'essential'
                      ? 'bg-amber-500/20 text-amber-300 border border-amber-500/35'
                      : 'bg-slate-800 text-slate-300 border border-slate-700'
                  }`}
                >
                  {item.priority === 'essential'
                    ? lang === 'zh'
                      ? '必备'
                      : 'Essential'
                    : lang === 'zh'
                    ? '建议'
                    : 'Recommended'}
                </span>
              </div>
              <p className="text-xs text-slate-400 leading-relaxed">
                {lang === 'zh' ? item.detail_zh : item.detail_en}
              </p>
            </div>
          </div>
        ))}
      </div>
    </div>

    <div className="glass-panel rounded-2xl p-5 space-y-3 border border-slate-700/40">
      <h3 className="text-sm font-semibold flex items-center gap-2">
        <AlertTriangle className="w-4 h-4 text-amber-400" />
        {lang === 'zh' ? '风险与多模型分歧提示' : 'Risk & Divergence Advisories'}
      </h3>
      {riskFlags.length === 0 ? (
        <div className="rounded-xl p-4 bg-emerald-500/10 border border-emerald-500/30 flex items-center gap-3 text-xs text-emerald-300">
          <ShieldCheck className="w-5 h-5 shrink-0 text-emerald-400" />
          <div>
            <div className="font-semibold">
              {lang === 'zh'
                ? '目标时段无显著高危气象或模型分歧风险'
                : 'No Significant Weather Hazards or Model Divergence'}
            </div>
            <p className="text-emerald-200/75 mt-0.5">
              {lang === 'zh'
                ? '各大数值模型在该日预报结论相对一致，可按常规穿衣清单放心出行。'
                : 'Numerical weather models agree closely for this window; follow standard attire tips.'}
            </p>
          </div>
        </div>
      ) : (
        <div className="space-y-2.5">
          {riskFlags.map((flag, idx) => {
            const isHigh = flag.severity === 'high';
            return (
              <div
                key={idx}
                className={`rounded-xl p-3 border flex items-start gap-3 ${
                  isHigh ? 'bg-rose-500/12 border-rose-500/35' : 'bg-amber-500/10 border-amber-500/30'
                }`}
              >
                <AlertTriangle
                  className={`w-4 h-4 mt-0.5 shrink-0 ${isHigh ? 'text-rose-400' : 'text-amber-400'}`}
                />
                <div className="space-y-0.5 text-xs">
                  <div className={`font-semibold ${isHigh ? 'text-rose-300' : 'text-amber-300'}`}>
                    {lang === 'zh' ? flag.title_zh : flag.title_en}
                  </div>
                  <p className="text-slate-300 leading-relaxed">
                    {lang === 'zh' ? flag.detail_zh : flag.detail_en}
                  </p>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  </div>
);
