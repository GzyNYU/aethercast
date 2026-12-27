import { useEffect, useRef } from 'react';
import * as echarts from 'echarts/core';
import { BarChart, CustomChart, HeatmapChart, LineChart } from 'echarts/charts';
import {
  GridComponent,
  LegendComponent,
  TooltipComponent,
  VisualMapComponent,
} from 'echarts/components';
import { CanvasRenderer } from 'echarts/renderers';
import type { ECBasicOption } from 'echarts/types/dist/shared';

echarts.use([
  LineChart,
  BarChart,
  HeatmapChart,
  CustomChart,
  GridComponent,
  TooltipComponent,
  LegendComponent,
  VisualMapComponent,
  CanvasRenderer,
]);

export { echarts };

/**
 * Shared tree-shaken ECharts hook with ResizeObserver and lazy container support
 * (handles conditionally rendered containers like Backtest Lab after data arrives).
 */
export function useECharts(
  option: ECBasicOption | null,
  onClick?: (params: { dataIndex?: number }) => void
) {
  const containerRef = useRef<HTMLDivElement>(null);
  const chartRef = useRef<echarts.ECharts | null>(null);
  const roRef = useRef<ResizeObserver | null>(null);
  const onClickRef = useRef(onClick);
  onClickRef.current = onClick;

  useEffect(() => {
    const el = containerRef.current;
    if (!el || !option) return;

    if (!chartRef.current || chartRef.current.getDom() !== el) {
      if (roRef.current) {
        roRef.current.disconnect();
        roRef.current = null;
      }
      if (chartRef.current) {
        chartRef.current.dispose();
        chartRef.current = null;
      }
      const chart = echarts.init(el);
      chartRef.current = chart;
      chart.on('click', (params) => {
        onClickRef.current?.(params as { dataIndex?: number });
      });
      const ro = new ResizeObserver(() => {
        chart.resize();
      });
      ro.observe(el);
      roRef.current = ro;
    }

    chartRef.current.setOption(option, true);
  }, [option]);

  useEffect(() => {
    return () => {
      if (roRef.current) {
        roRef.current.disconnect();
        roRef.current = null;
      }
      if (chartRef.current) {
        chartRef.current.dispose();
        chartRef.current = null;
      }
    };
  }, []);

  return containerRef;
}
