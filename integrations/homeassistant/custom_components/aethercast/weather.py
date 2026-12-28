"""WeatherEntity exposing AetherCast fused weather & P10–P90 forecasts."""
from __future__ import annotations

from homeassistant.components.weather import Forecast, WeatherEntity, WeatherEntityFeature
from homeassistant.const import UnitOfPressure, UnitOfSpeed, UnitOfTemperature
from homeassistant.helpers.update_coordinator import CoordinatorEntity

from . import DOMAIN


async def async_setup_entry(hass, entry, async_add_entities):
    coordinator = hass.data[DOMAIN][entry.entry_id]
    async_add_entities([AetherCastWeatherEntity(coordinator, entry.data.get("city_id", "city-london"))])


class AetherCastWeatherEntity(CoordinatorEntity, WeatherEntity):
    _attr_has_entity_name = True
    _attr_native_temperature_unit = UnitOfTemperature.CELSIUS
    _attr_native_pressure_unit = UnitOfPressure.HPA
    _attr_native_wind_speed_unit = UnitOfSpeed.METERS_PER_SECOND
    _attr_supported_features = WeatherEntityFeature.FORECAST_DAILY

    def __init__(self, coordinator, city_id: str) -> None:
        super().__init__(coordinator)
        self._attr_unique_id = f"aethercast_weather_{city_id}"
        self._attr_name = f"AetherCast {coordinator.data.get('city', city_id)}"

    @property
    def condition(self):
        return self.coordinator.data.get("condition")

    @property
    def native_temperature(self):
        return self.coordinator.data.get("temperature")

    @property
    def native_apparent_temperature(self):
        return self.coordinator.data.get("apparent_temperature")

    @property
    def humidity(self):
        return self.coordinator.data.get("humidity")

    @property
    def native_pressure(self):
        return self.coordinator.data.get("pressure")

    @property
    def native_wind_speed(self):
        return self.coordinator.data.get("wind_speed")

    @property
    def extra_state_attributes(self):
        d = self.coordinator.data
        return {
            "temp_p10_c": d.get("temp_p10"),
            "temp_p90_c": d.get("temp_p90"),
            "consensus_score": d.get("consensus_score"),
            "metar_assimilation_delta_c": d.get("metar_assimilation_delta_c"),
            "active_sources": d.get("active_sources"),
        }

    async def async_forecast_daily(self) -> list[Forecast]:
        return [
            {
                "datetime": item["datetime"],
                "condition": item["condition"],
                "native_temperature": item["temperature"],
                "native_templow": item["templow"],
                "precipitation_probability": item.get("precipitation_probability"),
            }
            for item in self.coordinator.data.get("forecast", [])
        ]
