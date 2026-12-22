// Stands in for the Google Maps JavaScript API, so that the tests need neither a
// key nor the internet. It knows only what map.js uses and shows no real map:
// one degree is always PIXELS_PER_DEGREE wide, whatever the zoom.
(() => {
  const PIXELS_PER_DEGREE = 2;
  const literal = (position) => ({ lat: Number(position.lat), lng: Number(position.lng) });
  // Google never gives out more than 180 degrees either.
  const wrapped = (lng) => ((((lng + 180) % 360) + 360) % 360) - 180;
  const latLng = ({ lat, lng }) => ({ toJSON: () => literal({ lat, lng: wrapped(lng) }) });

  class Overlay {
    constructor(options) {
      this.options = options;
      this.setMap(options.map);
    }
    setMap(map) {
      this.map?.overlays.delete(this);
      this.map = map;
      map?.overlays.add(this);
    }
    setBounds(bounds) {
      this.options.bounds = bounds;
    }
  }

  class Marker extends HTMLElement {
    #map = null;
    constructor({ map, position, title }) {
      super();
      this.style.cssText = "position: absolute; inset: 50% auto auto 50%";
      this.position = position;
      this.title = title ?? "";
      this.map = map;
    }
    set map(map) {
      this.#map?.overlays.delete(this);
      this.#map = map;
      if (map) {
        map.overlays.add(this);
        map.host.append(this);
      } else {
        this.remove();
      }
    }
    get map() {
      return this.#map;
    }
  }
  customElements.define("stub-marker", Marker);

  class Map {
    constructor(host, options) {
      this.host = host;
      this.options = options;
      this.centre = literal(options.center);
      this.overlays = new Set();
      this.listeners = {};
      host.dataset.mapType = options.mapTypeId;
      host.dataset.mapId = options.mapId;
      host.tabIndex = 0;
      const report = (name) => (event) => {
        const box = host.getBoundingClientRect();
        const position = {
          lat: this.centre.lat - (event.clientY - box.top - box.height / 2) / PIXELS_PER_DEGREE,
          lng: this.centre.lng + (event.clientX - box.left - box.width / 2) / PIXELS_PER_DEGREE,
        };
        this.listeners[name]?.forEach((listener) => listener({ latLng: latLng(position) }));
      };
      host.addEventListener("click", report("click"));
      host.addEventListener("mousemove", report("mousemove"));
      host.addEventListener("contextmenu", report("rightclick"));
      window.stubMap = this;
    }
    addListener(name, listener) {
      (this.listeners[name] ??= []).push(listener);
    }
    setOptions(options) {
      Object.assign(this.options, options);
    }
    getCenter() {
      return latLng(this.centre);
    }
    getBounds() {
      return { toJSON: () => ({ south: 40, west: 0, north: 60, east: 30 }) };
    }
    fitBounds(bounds) {
      this.fitted = bounds;
    }
    panTo(position) {
      this.centre = literal(position);
    }
    setZoom(zoom) {
      this.zoom = zoom;
    }
  }

  class PlaceAutocompleteElement extends HTMLElement {
    connectedCallback() {
      this.innerHTML = '<input type="text" aria-label="Google place search" style="width:100%;height:44px">';
      this.firstChild.placeholder = this.placeholder ?? "";
    }
  }
  customElements.define("gmp-place-autocomplete", PlaceAutocompleteElement);

  const libraries = {
    core: { event: { clearInstanceListeners: (map) => (map.listeners = {}) } },
    maps: { Map, Rectangle: Overlay },
    marker: { AdvancedMarkerElement: Marker },
    places: { PlaceAutocompleteElement },
  };
  window.google = { maps: { importLibrary: async (name) => libraries[name] } };
  window[new URL(document.currentScript.src).searchParams.get("callback")]();
})();
