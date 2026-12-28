"""Diagnostic sensors exposing model consensus, P10–P90 spread & METAR assimilation delta."""
from __future__ import annotations

from homeassistant.components.sensor import SensorDeviceClass, SensorEntity, SensorStateClass
from homeassistant.const import PERCENTAGE, UnitOfTemperature
from homeassistant.helpers.update_coordinator import CoordinatorEntity

from . import DOMAIN


async def async_setup_entry(hass, entry, async_add_entities):
    coordinator = hass.data[DOMAIN][entry.entry_id]
    city_id = entry.data.get("city_id", "city-london")
    async_add_entities(
        [
            AetherCastMetricSensor(coordinator, city_id, "consensus_score", "Model Consensus", PERCENTAGE, None),
            AetherCastMetricSensor(coordinator, city_id, "temp_spread", "Model Spread", UnitOfTemperature.CELSIUS, SensorDeviceClass.TEMPERATURE),
            AetherCastMetricSensor(coordinator, city_id, "metar_assimilation_delta_c", "METAR Assimilation Delta", UnitOfTemperature.CELSIUS, SensorDeviceClass.TEMPERATURE),
        ]
    )


class AetherCastMetricSensor(CoordinatorEntity, SensorEntity):
    _attr_state_class = SensorStateClass.MEASUREMENT

    def __init__(self, coordinator, city_id: str, key: str, label: str, unit: str, device_class) -> None:
        super().__init__(coordinator)
        self._key = key
        self._attr_unique_id = f"aethercast_{city_id}_{key}"
        self._attr_name = f"AetherCast {coordinator.data.get('city', city_id)} {label}"
        self._attr_native_unit_of_measurement = unit
        self._attr_device_class = device_class

    @property
    def native_value(self):
        return self.coordinator.data.get(self._key)
