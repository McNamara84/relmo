// Bridge between RELMO and the Google Maps JavaScript API.
//
// Rust decides what the form contains. This file only draws, and reports what was
// drawn. Shapes travel as JSON in the form of `relmo_core::coverage::Shape`.

const RED = "#ff0000";
const RECTANGLE = {
  strokeColor: RED,
  strokeOpacity: 0.8,
  strokeWeight: 2,
  fillColor: RED,
  fillOpacity: 0.35,
  clickable: false,
};
// Two clicks within this time are a double click, which zooms instead of drawing.
const DOUBLE_CLICK_MS = 150;
const START = { center: { lat: 52.379, lng: 13.066 }, zoom: 2 };

let loading;

function loadApi(key, language) {
  if (window.google?.maps?.importLibrary) {
    return Promise.resolve();
  }
  loading ??= new Promise((resolve, reject) => {
    const parameters = new URLSearchParams({
      key,
      language,
      v: "weekly",
      loading: "async",
      callback: "relmoMapsLoaded",
    });
    window.relmoMapsLoaded = resolve;
    const script = document.createElement("script");
    script.src = `https://maps.googleapis.com/maps/api/js?${parameters}`;
    script.async = true;
    // Google gives the same one to everything that it adds.
    script.nonce = document.querySelector("script[nonce]")?.nonce ?? "";
    script.onerror = () => {
      // The next attempt starts from the beginning.
      loading = undefined;
      script.remove();
      reject(new Error("Google Maps is not reachable"));
    };
    document.head.append(script);
  });
  return loading;
}

/** The shorter way from one meridian to another, positive to the east. */
const turn = (from, to) => ((to - from + 540) % 360) - 180;

/** The same meridian between -180 and 180. */
const wrapped = (lng) => (Math.abs(lng) > 180 ? turn(0, lng) : lng);

/** Degrees from west to east. Where the west has the larger number, the 180th meridian
 * lies in between. */
const widthOf = ({ west, east }) => (west > east ? east - west + 360 : east - west);

/** A rectangle between two corners. `way` says how many degrees lie between them, positive
 * to the east, because the numbers alone fit to both ways around the earth. */
function rectangleFrom(a, b, way) {
  const isFull = Math.abs(way) >= 360;
  const [west, east] = isFull ? [-180, 180] : way < 0 ? [b.lng, a.lng] : [a.lng, b.lng];
  return {
    kind: "rectangle",
    south: Math.min(a.lat, b.lat),
    west,
    north: Math.max(a.lat, b.lat),
    east,
  };
}

function boundsOf(shape) {
  return shape.kind === "point"
    ? { south: shape.lat, west: shape.lng, north: shape.lat, east: shape.lng }
    : { south: shape.south, west: shape.west, north: shape.north, east: shape.east };
}

/**
 * Opens a map in `host` and a place search in `searchHost`.
 *
 * `emit(event, payload)` reports "shape" with a shape as JSON, "corner" with
 * "true" or "false" for a rectangle that has only one corner yet, and "denied"
 * when Google rejects the key.
 */
export async function openMap(host, searchHost, optionsJson, emit) {
  const options = JSON.parse(optionsJson);
  // Google calls this function by name.
  window.gm_authFailure = () => emit("denied", "");
  await loadApi(options.apiKey, options.language);
  const [core, maps, markers] = await Promise.all([
    google.maps.importLibrary("core"),
    google.maps.importLibrary("maps"),
    google.maps.importLibrary("marker"),
  ]);
  const map = new maps.Map(host, {
    ...START,
    mapTypeId: "satellite",
    // Markers need a map ID. Google offers this one for trying things out.
    mapId: options.mapId ?? "DEMO_MAP_ID",
    colorScheme: options.dark ? "DARK" : "LIGHT",
    mapTypeControl: true,
    streetViewControl: false,
    fullscreenControl: false,
    draggableCursor: null,
  });
  const relmoMap = new RelmoMap(map, core, maps, markers, options, emit);
  relmoMap.addPlaceSearch(searchHost, options.searchText).catch((error) => {
    // The key may not cover the Places API. The map is still useful without it.
    console.warn("Place search is not available:", error);
  });
  return relmoMap;
}

class RelmoMap {
  #map;
  #core;
  #maps;
  #markers;
  #number;
  #emit;
  #tool = "move";
  #drawn = [];
  #corner = null;
  /** The last position of the pointer since the corner, and how far it moved sideways. */
  #last = null;
  #way = 0;
  #preview = null;
  #click = null;

  constructor(map, core, maps, markers, options, emit) {
    this.#map = map;
    this.#core = core;
    this.#maps = maps;
    this.#markers = markers;
    this.#number = options.number;
    this.#emit = emit;

    for (const other of options.others) {
      this.#draw(other.shape, other.number);
    }
    if (options.shape) {
      this.#drawn = this.#draw(options.shape, this.#number);
      this.#show(options.shape);
    }
    map.addListener("click", (event) => this.#onClick(event.latLng.toJSON()));
    map.addListener("mousemove", (event) => this.#onMove(event.latLng.toJSON()));
    map.addListener("rightclick", () => this.cancelCorner());
  }

  /** "move", "point" or "rectangle" */
  setTool(tool) {
    this.cancelCorner();
    this.#tool = tool;
    this.#map.setOptions({ draggableCursor: tool === "move" ? null : "crosshair" });
  }

  /** Forgets the first corner of a rectangle. Returns whether there was one. */
  cancelCorner() {
    clearTimeout(this.#click);
    this.#click = null;
    this.#preview?.setMap(null);
    this.#preview = null;
    const had = this.#corner !== null;
    this.#corner = null;
    if (had) {
      this.#emit("corner", "false");
    }
    return had;
  }

  /** Replaces the shape of this entry. `null` removes it. */
  setShape(json) {
    this.cancelCorner();
    this.#removeDrawn();
    if (json) {
      this.#drawn = this.#draw(JSON.parse(json), this.#number);
    }
  }

  pointAtCentre() {
    const { lat, lng } = this.#map.getCenter().toJSON();
    this.#finish({ kind: "point", lat, lng });
  }

  visibleArea() {
    const bounds = this.#map.getBounds();
    if (bounds) {
      this.#finish({ kind: "rectangle", ...bounds.toJSON() });
    }
  }

  close() {
    this.cancelCorner();
    this.#core.event.clearInstanceListeners(this.#map);
    window.gm_authFailure = undefined;
  }

  async addPlaceSearch(host, text) {
    const { PlaceAutocompleteElement } = await google.maps.importLibrary("places");
    const search = new PlaceAutocompleteElement({});
    search.placeholder = text;
    let marker = null;
    this.#map.addListener("bounds_changed", () => {
      search.locationBias = this.#map.getBounds();
    });
    search.addEventListener("gmp-select", async ({ placePrediction }) => {
      const place = placePrediction.toPlace();
      await place.fetchFields({ fields: ["location", "viewport"] });
      if (marker) {
        marker.map = null;
      }
      if (place.viewport) {
        this.#map.fitBounds(place.viewport);
      } else if (place.location) {
        this.#map.panTo(place.location);
        this.#map.setZoom(15);
      }
      if (place.location) {
        marker = new this.#markers.AdvancedMarkerElement({ map: this.#map, position: place.location });
      }
    });
    host.replaceChildren(search);
  }

  #onClick(position) {
    if (this.#tool === "move") {
      return;
    }
    if (this.#click !== null) {
      clearTimeout(this.#click);
      this.#click = null;
      return;
    }
    this.#click = setTimeout(() => {
      this.#click = null;
      this.#place(position);
    }, DOUBLE_CLICK_MS);
  }

  #place(position) {
    if (this.#tool === "point") {
      this.#finish({ kind: "point", ...position });
    } else if (this.#corner === null) {
      this.#corner = position;
      this.#last = position;
      this.#way = 0;
      this.#preview = new this.#maps.Rectangle({
        ...RECTANGLE,
        map: this.#map,
        bounds: boundsOf(rectangleFrom(position, position, 0)),
      });
      this.#emit("corner", "true");
    } else {
      this.#follow(position);
      this.#finish(rectangleFrom(this.#corner, position, this.#way));
    }
  }

  #onMove(position) {
    if (this.#corner === null) {
      return;
    }
    this.#follow(position);
    this.#preview.setBounds(boundsOf(rectangleFrom(this.#corner, position, this.#way)));
  }

  /** Follows the pointer, also over the 180th meridian. */
  #follow(position) {
    this.#way += turn(this.#last.lng, position.lng);
    this.#last = position;
  }

  #finish(shape) {
    this.setShape(JSON.stringify(shape));
    this.#emit("shape", JSON.stringify(shape));
  }

  #removeDrawn() {
    for (const overlay of this.#drawn) {
      if (overlay.setMap) {
        overlay.setMap(null);
      } else {
        overlay.map = null;
      }
    }
    this.#drawn = [];
  }

  /** Draws a shape with the number of its entry and returns what was added. */
  #draw(shape, number) {
    const label = document.createElement("div");
    label.className = shape.kind === "point" ? "map-pin" : "map-number";
    label.textContent = number;
    const { south, west, north, east } = boundsOf(shape);
    const marker = new this.#markers.AdvancedMarkerElement({
      map: this.#map,
      position: { lat: (south + north) / 2, lng: wrapped(west + widthOf({ west, east }) / 2) },
      title: String(number),
    });
    marker.append(label);
    if (shape.kind === "point") {
      return [marker];
    }
    const rectangle = new this.#maps.Rectangle({
      ...RECTANGLE,
      map: this.#map,
      bounds: boundsOf(shape),
    });
    return [marker, rectangle];
  }

  /** Moves the map to a shape and leaves half its size as margin, at least two degrees. */
  #show(shape) {
    const { south, west, north, east } = boundsOf(shape);
    const vertical = (north - south) / 2 || 2;
    const width = widthOf({ west, east });
    const horizontal = width / 2 || 2;
    const isFull = width + 2 * horizontal >= 360;
    this.#map.fitBounds({
      south: Math.max(south - vertical, -90),
      west: isFull ? -180 : wrapped(west - horizontal),
      north: Math.min(north + vertical, 90),
      east: isFull ? 180 : wrapped(east + horizontal),
    });
  }
}
