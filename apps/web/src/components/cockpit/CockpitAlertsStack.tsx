import React from 'react';
import { AlertTriangle, BellRing, ShieldAlert } from 'lucide-react';
import type { FusedHourlyPoint, FusedWeatherReport } from '../../lib/types';

interface CockpitAlertsStackProps {
  report: FusedWeatherReport;
  lang: 'zh' | 'en';
  onSelectAuditHour: (pt: FusedHourlyPoint) => void;
}

export const CockpitAlertsStack: React.FC<CockpitAlertsStackProps> = ({
  report,
  lang,
  onSelectAuditHour,
}) => {
  if (
    report.alerts.length === 0 &&
    report.custom_alerts.length === 0 &&
    report.divergence_alerts.length === 0
  ) {
    return null;
  }
  const setSelectedAuditHour = onSelectAuditHour;
  return (
        <div className="space-y-2.5">
          {report.alerts.slice(0, 2).map((a, idx) => (
            <div
              key={`off-${idx}`}
              className="rounded-xl px-4 py-3 bg-rose-500/15 border border-rose-500/40 flex items-start gap-3"
            >
              <ShieldAlert className="w-5 h-5 text-rose-400 shrink-0 mt-0.5" />
              <div className="min-w-0">
                <div className="text-sm font-semibold text-rose-300">
                  [{a.source}] {a.event} · {a.severity}
                </div>
                <div className="text-xs text-rose-200/85 mt-0.5 line-clamp-2">{a.headline || a.description}</div>
              </div>
            </div>
          ))}

          {report.custom_alerts.map((ca) => (
            <div
              key={ca.rule_id}
              className="rounded-xl px-4 py-2.5 bg-violet-500/15 border border-violet-400/35 flex items-center gap-3 text-xs sm:text-sm text-violet-200"
            >
              <BellRing className="w-4 h-4 text-violet-300 shrink-0" />
              <span>
                <b className="text-violet-300 mr-1.5">{lang === 'zh' ? '自定义规则触发:' : 'Custom Alert:'}</b>
                {lang === 'zh' ? ca.message_zh : ca.message_en}
              </span>
            </div>
          ))}

          {report.divergence_alerts.map((d, idx) => (
            <button
              key={`div-${idx}`}
              onClick={() => {
                const match = report.hourly.find((h) => h.timestamp === d.timestamp);
                if (match) setSelectedAuditHour(match);
              }}
              className="w-full text-left rounded-xl px-4 py-3 bg-amber-500/12 border border-amber-500/35 hover:bg-amber-500/18 transition-colors flex items-center justify-between gap-3 cursor-pointer"
            >
              <div className="flex items-start gap-3">
                <AlertTriangle className="w-4 h-4 text-amber-400 shrink-0 mt-0.5" />
                <div className="text-xs sm:text-sm text-amber-200">
                  <span className="font-semibold text-amber-300 mr-1.5">
                    {lang === 'zh' ? '多源分歧预警:' : 'Model Divergence:'}
                  </span>
                  {lang === 'zh' ? d.summary_zh : d.summary_en}
                </div>
              </div>
              <span className="text-[11px] text-amber-300 underline shrink-0">
                {lang === 'zh' ? '审计详情' : 'Audit'}
              </span>
            </button>
          ))}
        </div>
  );
};
