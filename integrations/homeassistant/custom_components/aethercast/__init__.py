"""AetherCast custom integration for Home Assistant (polls local AetherCast REST API)."""
from __future__ import annotations

from datetime import timedelta
import logging

from homeassistant.core import HomeAssistant
from homeassistant.helpers.aiohttp_client import async_get_clientsession
from homeassistant.helpers.update_coordinator import DataUpdateCoordinator, UpdateFailed

DOMAIN = "aethercast"
PLATFORMS = ["weather", "sensor"]
_LOGGER = logging.getLogger(__name__)


async def async_setup_entry(hass: HomeAssistant, entry) -> bool:
    base_url = entry.data.get("url", "http://127.0.0.1:8787").rstrip("/")
    city_id = entry.data.get("city_id", "city-london")
    session = async_get_clientsession(hass)

    async def _async_update():
        url = f"{base_url}/api/ha/weather/{city_id}"
        try:
            async with session.get(url, timeout=15) as resp:
                if resp.status != 200:
                    raise UpdateFailed(f"HTTP {resp.status} from {url}")
                return await resp.json()
        except Exception as err:
            raise UpdateFailed(f"Failed to fetch AetherCast data: {err}") from err

    coordinator = DataUpdateCoordinator(
        hass,
        _LOGGER,
        name=f"aethercast_{city_id}",
        update_method=_async_update,
        update_interval=timedelta(minutes=15),
    )
    await coordinator.async_config_entry_first_refresh()

    hass.data.setdefault(DOMAIN, {})[entry.entry_id] = coordinator
    await hass.config_entries.async_forward_entry_setups(entry, PLATFORMS)
    return True


async def async_unload_entry(hass: HomeAssistant, entry) -> bool:
    ok = await hass.config_entries.async_unload_platforms(entry, PLATFORMS)
    if ok:
        hass.data[DOMAIN].pop(entry.entry_id, None)
    return ok
