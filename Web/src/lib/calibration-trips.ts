export interface CalTrip { n: number; from: { name: string; lat: number; lon: number }; to: { name: string; lat: number; lon: number }; why: string; link: string }
export const CAL_TRIPS: CalTrip[] = [
  {
    "n": 1,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Rossia Mall",
      "lat": 40.17201,
      "lon": 44.51296
    },
    "why": "very short: shows the minimum price",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.172008&end-lon=44.512964&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 2,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Cascade",
      "lat": 40.19142,
      "lon": 44.51556
    },
    "why": "short, about 3 km by road",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.191424&end-lon=44.515562&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 3,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Dalma Garden Mall",
      "lat": 40.1794,
      "lon": 44.48831
    },
    "why": "about 3 km by road",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.179396&end-lon=44.488309&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 4,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Railway Station",
      "lat": 40.15508,
      "lon": 44.50821
    },
    "why": "about 3 km by road, south",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.155076&end-lon=44.508208&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 5,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Victory Park",
      "lat": 40.19633,
      "lon": 44.52209
    },
    "why": "about 5 km by road, north",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.196327&end-lon=44.522088&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 6,
    "from": {
      "name": "Arabkir",
      "lat": 40.20783,
      "lon": 44.50952
    },
    "to": {
      "name": "Erebuni Fortress",
      "lat": 40.1403,
      "lon": 44.53815
    },
    "why": "cross-town north to south, about 13 km by road",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.207829&start-lon=44.509520&end-lat=40.140305&end-lon=44.538147&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 7,
    "from": {
      "name": "Nor Nork",
      "lat": 40.18823,
      "lon": 44.5679
    },
    "to": {
      "name": "Shengavit",
      "lat": 40.15121,
      "lon": 44.48323
    },
    "why": "cross-town east to south-west, about 12 km by road",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.188227&start-lon=44.567898&end-lat=40.151212&end-lon=44.483227&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 8,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Zvartnots Airport",
      "lat": 40.1494,
      "lon": 44.4019
    },
    "why": "airport run, part outside the city",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.149397&end-lon=44.401899&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 9,
    "from": {
      "name": "Zvartnots Airport",
      "lat": 40.1494,
      "lon": 44.4019
    },
    "to": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "why": "airport pickup (opposite direction)",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.149397&start-lon=44.401899&end-lat=40.178026&end-lon=44.512877&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 10,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Abovyan",
      "lat": 40.27148,
      "lon": 44.6334
    },
    "why": "out of town, about 18 km",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.271476&end-lon=44.633395&appmetrica_tracking_id=1178268795219780156&lang=en"
  },
  {
    "n": 11,
    "from": {
      "name": "Republic Square",
      "lat": 40.17803,
      "lon": 44.51288
    },
    "to": {
      "name": "Garni",
      "lat": 40.11748,
      "lon": 44.73406
    },
    "why": "long out-of-town, about 29 km",
    "link": "https://3.redirect.appmetrica.yandex.com/route?start-lat=40.178026&start-lon=44.512877&end-lat=40.117484&end-lon=44.734059&appmetrica_tracking_id=1178268795219780156&lang=en"
  }
];
