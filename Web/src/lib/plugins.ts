import type { Lang } from "./i18n";

type L = Record<Lang, string>;

export interface Plugin {
  id: string;
  name: string;
  logo: string;
  repo: string;
  author: string;
  website: string;
  host: string;
  license: "MIT" | "non-commercial";
  login: boolean;
  tools: string[];
  short: L;
  long: L;
  safety: L;
  after: L;
}

export const PLUGINS: Plugin[] = [
  {
    id: "yerevan-aqi",
    name: "Yerevan Air Quality",
    logo: "/logos/yerevan-emblem.svg",
    repo: "hayrapetian/yerevan-aqi-mcp",
    author: "hayrapetian",
    website: "https://gis.yerevan.am",
    host: "gis.yerevan.am",
    license: "MIT",
    login: false,
    tools: ["get_nearest_sensor", "get_all_devices", "get_device_current", "get_city_average", "get_worst_locations", "get_device_history", "get_devices_by_aqi", "get_historical_trend"],
    short: {
      en: "Live air quality from 50+ Yerevan sensors, with history and trends.",
      ru: "Качество воздуха в реальном времени с 50+ датчиков Еревана, история и тренды.",
      hy: "Օդի որակը իրական ժամանակում Երևանի 50+ սենսորներից, պատմություն և միտումներ։",
    },
    long: {
      en: "Reads the official Yerevan GIS platform: current AQI, PM2.5, PM10, NO2, O3, temperature, humidity and wind from more than 50 city sensors. Find the sensor nearest to an address, see the city average, the most polluted places in the last day, and hourly or daily history. Uses open municipal data, no account needed.",
      ru: "Читает официальную ГИС-платформу Еревана: текущие AQI, PM2.5, PM10, NO2, O3, температуру, влажность и ветер с более чем 50 городских датчиков. Находит ближайший к адресу датчик, показывает среднее по городу, самые загрязнённые места за сутки и историю по часам и дням. Открытые данные мэрии, аккаунт не нужен.",
      hy: "Կարդում է Երևանի պաշտոնական GIS հարթակը՝ ընթացիկ AQI, PM2.5, PM10, NO2, O3, ջերմաստիճան, խոնավություն և քամի՝ քաղաքի ավելի քան 50 սենսորից։ Գտնում է հասցեին ամենմոտ սենսորը, ցույց է տալիս քաղաքի միջինը, վերջին օրվա ամենաաղտոտված վայրերը և պատմությունը ըստ ժամերի ու օրերի։ Համայնքապետարանի բաց տվյալներ, հաշիվ պետք չէ։",
    },
    safety: {
      en: "Read only. Fetches public data from gis.yerevan.am.",
      ru: "Только чтение. Получает открытые данные с gis.yerevan.am.",
      hy: "Միայն ընթերցում։ Ստանում է բաց տվյալներ gis.yerevan.am-ից։",
    },
    after: {
      en: "Try: “How is the air near Arabkir right now?”",
      ru: "Попробуйте: «Какой сейчас воздух в районе Арабкира?»",
      hy: "Փորձեք՝ «Ինչպիսի՞ն է օդը հիմա Արաբկիրում»։",
    },
  },
  {
    id: "yerevan-city",
    name: "Yerevan City Cart",
    logo: "/logos/yerevan-city.png",
    repo: "tjvjk/yerevan-city-mcp",
    author: "tjvjk",
    website: "https://yerevan-city.am",
    host: "yerevan-city.am",
    license: "non-commercial",
    login: true,
    tools: ["search_products", "add_to_cart", "remove_from_cart", "get_cart", "list_addresses", "request_login_code", "confirm_login_code"],
    short: {
      en: "Fills your yerevan-city.am cart with the groceries from your list. Checkout stays with you.",
      ru: "Собирает вашу корзину на yerevan-city.am из списка продуктов. Оплата остаётся за вами.",
      hy: "Լցնում է ձեր yerevan-city.am զամբյուղը ձեր ցանկի մթերքներով։ Վճարումը մնում է ձեզ։",
    },
    long: {
      en: "Puts your groceries into YOUR yerevan-city.am account cart. Make a shopping list in Corro, and the items it buys at Yerevan City go into the cart in one click (or ask Corro to do it). It can also find products by name and read back the cart with its total. It never pays and never places an order: checkout always happens in your own browser or app. Sign in once with your phone number and an SMS code; the session is kept on your computer.",
      ru: "Кладёт продукты в корзину ВАШЕГО аккаунта yerevan-city.am. Составьте список покупок в Corro, и товары, которые он покупает в Yerevan City, попадут в корзину одним нажатием (или попросите Corro). Также ищет товары по названию и показывает корзину с итогом. Никогда не платит и не оформляет заказ: оплата всегда в вашем браузере или приложении. Вход один раз по номеру телефона и коду из SMS; сессия хранится на вашем компьютере.",
      hy: "Մթերքները լցնում է ՁԵՐ yerevan-city.am հաշվի զամբյուղում։ Կազմեք գնումների ցանկ Corro-ում, և այն, ինչ գնում է Yerevan City-ում, մեկ սեղմումով կմտնի զամբյուղ (կամ խնդրեք Corro-ին)։ Կարող է նաև գտնել ապրանքներ ըստ անվան և կարդալ զամբյուղն ընդհանուր գումարով։ Երբեք չի վճարում և պատվեր չի ձևակերպում․ վճարումը միշտ կատարվում է ձեր դիտարկիչում կամ հավելվածում։ Մուտք՝ մեկ անգամ հեռախոսահամարով և SMS կոդով, սեսիան պահվում է ձեր համակարգչում։",
    },
    safety: {
      en: "Sends your phone number and cart items to yerevan-city.am only. Never pays or places an order. The sign-in session is saved on this computer.",
      ru: "Может отправлять ваш номер телефона и корзину на yerevan-city.am. Никогда не платит и не оформляет заказ.",
      hy: "Կարող է ուղարկել ձեր հեռախոսահամարը և զամբյուղը yerevan-city.am-ին։ Երբեք չի վճարում և պատվեր չի ձևակերպում։",
    },
    after: {
      en: "Try: “I need milk, bread and eggs. Find the cheapest and put what is at Yerevan City in my cart.”",
      ru: "Попробуйте: «Мне нужны молоко, хлеб и яйца. Найди дешевле всего и положи то, что в Yerevan City, в мою корзину».",
      hy: "Փորձեք՝ «Ինձ պետք են կաթ, հաց և ձու։ Գտիր ամենաէժանը և Yerevan City-ի ապրանքները դիր իմ զամբյուղում»։",
    },
  },
];

export const PLUGIN_UI: Record<Lang, {
  title: string; back: string; by: string; kind: string; connect: string; connecting: string; connected: string; disconnect: string; firstRun: string; unreachable: string; failed: string; notConnected: string; connectors: string; tools: string; showAll: string; showLess: string;
  signIn: string; signInRequired: string; signInNone: string; developer: string; community: string; unofficial: string; safety: string; authorization: string;
  licence: string; mit: string; nonCommercial: string; moreInfo: string; repo: string; site: string; foot: string; open: string;
}> = {
  en: {
    title: "Plugins", back: "Plugins", by: "By", kind: "MCP plugin", connect: "Connect", connecting: "Connecting…", connected: "Connected", disconnect: "Disconnect", firstRun: "The first connection can take up to a minute while the plugin is downloaded.", unreachable: "The Corro server is not reachable.", failed: "Could not connect", notConnected: "Not connected", connectors: "Connector", tools: "Tools",
    showAll: "Show all", showLess: "Show less", signIn: "Sign-in", signInRequired: "Required", signInNone: "Not needed", developer: "Developer", community: "Community",
    unofficial: "Unofficial: not affiliated with the service it connects to.", safety: "Safety and access", authorization: "Authorization", licence: "Licence",
    mit: "MIT", nonCommercial: "Free for non-commercial use only", moreInfo: "More info", repo: "Source code", site: "Service website",
    foot: "Plugins are MCP servers (Model Context Protocol) run by the Corro server. Once connected, Corro can use them in any chat.", open: "Open",
  },
  ru: {
    title: "Плагины", back: "Плагины", by: "От", kind: "MCP-плагин", connect: "Подключить", connecting: "Подключение…", connected: "Подключено", disconnect: "Отключить", firstRun: "Первое подключение может занять до минуты: плагин скачивается.", unreachable: "Сервер Corro недоступен.", failed: "Не удалось подключить", notConnected: "Не подключено", connectors: "Коннектор", tools: "Инструменты",
    showAll: "Показать все", showLess: "Свернуть", signIn: "Вход", signInRequired: "Нужен", signInNone: "Не нужен", developer: "Разработчик", community: "Сообщество",
    unofficial: "Неофициальный: не связан с сервисом, к которому подключается.", safety: "Безопасность и доступ", authorization: "Авторизация", licence: "Лицензия",
    mit: "MIT", nonCommercial: "Бесплатно только для некоммерческого использования", moreInfo: "Подробнее", repo: "Исходный код", site: "Сайт сервиса",
    foot: "Плагины — это MCP-серверы (Model Context Protocol), которые запускает сервер Corro. После подключения Corro использует их в любом чате.", open: "Открыть",
  },
  hy: {
    title: "Պլագիններ", back: "Պլագիններ", by: "Հեղինակ՝", kind: "MCP պլագին", connect: "Միացնել", connecting: "Միանում է…", connected: "Միացված է", disconnect: "Անջատել", firstRun: "Առաջին միացումը կարող է տևել մինչև մեկ րոպե՝ պլագինը ներբեռնվում է։", unreachable: "Corro սերվերը հասանելի չէ։", failed: "Չհաջողվեց միանալ", notConnected: "Միացված չէ", connectors: "Կոնեկտոր", tools: "Գործիքներ",
    showAll: "Ցույց տալ բոլորը", showLess: "Թաքցնել", signIn: "Մուտք", signInRequired: "Պահանջվում է", signInNone: "Պետք չէ", developer: "Մշակող", community: "Համայնք",
    unofficial: "Ոչ պաշտոնական․ կապ չունի այն ծառայության հետ, որին միանում է։", safety: "Անվտանգություն և հասանելիություն", authorization: "Թույլտվություն", licence: "Լիցենզիա",
    mit: "MIT", nonCommercial: "Անվճար՝ միայն ոչ առևտրային օգտագործման համար", moreInfo: "Ավելին", repo: "Սկզբնական կոդ", site: "Ծառայության կայք",
    foot: "Պլագինները MCP սերվերներ են (Model Context Protocol), որոնք գործարկում է Corro սերվերը։ Միացնելուց հետո Corro-ն կօգտագործի դրանք ցանկացած զրույցում։", open: "Բացել",
  },
};
