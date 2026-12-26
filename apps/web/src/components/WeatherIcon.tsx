import React from 'react';
import {
  Cloud,
  CloudDrizzle,
  CloudFog,
  CloudLightning,
  CloudMoon,
  CloudRain,
  CloudSnow,
  CloudSun,
  Moon,
  Snowflake,
  Sun,
} from 'lucide-react';
import type { CanonicalCondition, WeatherCategory } from '../lib/types';

interface Props {
  condition?: CanonicalCondition | null;
  category?: WeatherCategory;
  isDay?: boolean;
  className?: string;
}

export const WeatherIcon: React.FC<Props> = ({
  condition,
  category,
  isDay,
  className = 'w-6 h-6',
}) => {
  const cat = condition?.category ?? category ?? 'partly_cloudy';
  const day = condition?.is_day ?? isDay ?? true;

  switch (cat) {
    case 'clear':
      return day ? (
        <Sun className={`${className} text-amber-400 drop-shadow-[0_0_8px_rgba(251,191,36,0.55)]`} />
      ) : (
        <Moon className={`${className} text-indigo-300 drop-shadow-[0_0_8px_rgba(129,140,248,0.5)]`} />
      );
    case 'partly_cloudy':
      return day ? (
        <CloudSun className={`${className} text-amber-300`} />
      ) : (
        <CloudMoon className={`${className} text-sky-300`} />
      );
    case 'cloudy':
      return <Cloud className={`${className} text-slate-400`} />;
    case 'fog':
      return <CloudFog className={`${className} text-slate-300`} />;
    case 'drizzle':
      return <CloudDrizzle className={`${className} text-cyan-300`} />;
    case 'rain':
      return <CloudRain className={`${className} text-sky-400`} />;
    case 'freezing_rain':
    case 'sleet':
      return <CloudSnow className={`${className} text-cyan-200`} />;
    case 'snow':
      return <Snowflake className={`${className} text-sky-100 drop-shadow-[0_0_6px_rgba(186,230,253,0.6)]`} />;
    case 'thunderstorm':
      return (
        <CloudLightning
          className={`${className} text-violet-400 drop-shadow-[0_0_8px_rgba(167,139,250,0.65)]`}
        />
      );
    default:
      return <CloudSun className={`${className} text-sky-300`} />;
  }
};
