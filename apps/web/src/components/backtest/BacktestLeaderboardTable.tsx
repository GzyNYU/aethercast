import React from 'react';
import type { Lang, ModelAccuracyEntry } from '../../lib/types';

interface BacktestLeaderboardTableProps {
  leaderboard: ModelAccuracyEntry[];
  lang: Lang;
  isLight: boolean;
}

export const BacktestLeaderboardTable: React.FC<BacktestLeaderboardTableProps> = ({
  leaderboard,
  lang,
  isLight,
}) => (
  <div className="glass-card rounded-2xl p-5 overflow-x-auto">
    <h3 className="font-semibold text-base mb-3">
      {lang === 'zh'
        ? '多模型准度与概率评分榜 (MAE · RMSE · CRPS · 24h 谐波)'
        : 'Model Accuracy & Probabilistic Leaderboard'}
    </h3>
    <table className="w-full min-w-[640px] text-xs text-left border-collapse">
      <thead>
        <tr className="border-b border-slate-700/50 text-slate-400 whitespace-nowrap">
          <th className="py-2.5 pr-3">#</th>
          <th className={`py-2.5 pr-3 sticky left-0 z-10 ${isLight ? 'bg-white/95' : 'bg-slate-900/95'}`}>
            {lang === 'zh' ? '模型 / 策略' : 'Model / Strategy'}
          </th>
          <th className="py-2.5 px-2.5 text-right">MAE (°C)</th>
          <th className="py-2.5 px-2.5 text-right">RMSE (°C)</th>
          <th className="py-2.5 px-2.5 text-right">CRPS</th>
          <th className="py-2.5 px-2.5 text-right">Bias</th>
          <th className="py-2.5 px-2.5 text-right">Brier</th>
          <th className="py-2.5 px-2.5 text-right">{lang === 'zh' ? 'vs v1 增益' : 'vs v1'}</th>
          <th className="py-2.5 pl-2.5 text-right">{lang === 'zh' ? '权重' : 'W'}</th>
        </tr>
      </thead>
      <tbody className="divide-y divide-slate-800/60 tabular-nums whitespace-nowrap">
        {leaderboard.map((row, idx) => (
          <tr
            key={row.model_id}
            className={
              row.model_id === 'fusion_v2_huber'
                ? 'bg-sky-500/12 font-semibold'
                : row.model_id === 'baseline_v1_median'
                ? 'bg-amber-500/8'
                : ''
            }
          >
            <td className="py-2.5 pr-3 text-slate-400">{idx + 1}</td>
            <td className={`py-2.5 pr-3 font-sans sticky left-0 z-10 ${isLight ? 'bg-white/95' : 'bg-slate-900/95'}`}>
              <span className={row.model_id === 'fusion_v2_huber' ? 'text-sky-300 font-semibold' : ''}>
                {row.model_id === 'fusion_v2_huber'
                  ? lang === 'zh'
                    ? row.display_name
                    : 'v2 Dynamic Huber + 24h Harmonic'
                  : row.model_id === 'baseline_v1_median'
                  ? lang === 'zh'
                    ? row.display_name
                    : 'v1 Static Median Baseline'
                  : row.display_name}
              </span>
              {row.model_id === 'open_meteo_aifs' && (
                <span className="ml-1.5 inline-block text-[9px] px-1.5 py-0.5 rounded bg-pink-500/20 text-pink-300 border border-pink-500/40 font-semibold align-middle">
                  AI
                </span>
              )}
            </td>
            <td className="py-2.5 px-2.5 text-right font-semibold">{row.mae_temp_c.toFixed(3)}</td>
            <td className="py-2.5 px-2.5 text-right">{row.rmse_temp_c.toFixed(3)}</td>
            <td className="py-2.5 px-2.5 text-right text-cyan-300">{row.crps_temp_c.toFixed(3)}</td>
            <td
              className={`py-2.5 px-2.5 text-right ${
                row.mean_bias_c > 0.4 ? 'text-rose-400' : row.mean_bias_c < -0.4 ? 'text-sky-400' : 'text-slate-300'
              }`}
            >
              {row.mean_bias_c > 0 ? '+' : ''}
              {row.mean_bias_c.toFixed(2)}°
            </td>
            <td className="py-2.5 px-2.5 text-right">{row.brier_precip.toFixed(3)}</td>
            <td
              className={`py-2.5 px-2.5 text-right font-medium ${
                row.skill_vs_median_pct > 0 ? 'text-emerald-400' : row.skill_vs_median_pct < 0 ? 'text-rose-400' : 'text-slate-400'
              }`}
            >
              {row.skill_vs_median_pct > 0 ? '+' : ''}
              {row.skill_vs_median_pct.toFixed(1)}%
            </td>
            <td className="py-2.5 pl-2.5 text-right text-violet-300">
              {row.is_fusion ? '—' : row.learned_weight.toFixed(2)}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  </div>
);
