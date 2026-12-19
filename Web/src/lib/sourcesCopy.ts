import type { Lang } from "./i18n";

type Forms = { one: string; few?: string; many?: string; other: string };

export const plural = (lang: Lang, n: number, f: Forms): string => {
  const cat = new Intl.PluralRules(lang === "hy" ? "hy-AM" : lang).select(n);
  const word = (cat === "one" ? f.one : cat === "few" ? (f.few ?? f.other) : cat === "many" ? (f.many ?? f.other) : f.other);
  return `${n} ${word}`;
};

export interface SourcesCopy {
  hint: string; empty: string; noQuestion: string; openSite: string; lookups: string; links: string; technical: string; failed: string; stale: string; none: string;
  sources: (n: number) => string; sitesN: (n: number) => string; answers: (n: number) => string; lookupsN: (n: number) => string; items: (n: number) => string; pagesN: (n: number) => string; matchesN: (n: number) => string;
  names: { catalogue: string; register: string; web: string; cba: string; air: string; osm: string; estimate: string; yandex: string; mapbox: string; off: string };
  w: {
    prices: string; itemsPriced: (n: number) => string; productSearch: string; productPages: string; brandCompare: string; locations: string; rates: string; cbaRate: (d: string) => string;
    lookup: string; noMatch: string; routing: string; routingEstimate: string; tariffs: string; tariffsBuiltIn: string; traffic: string; webResults: (n: number) => string; pagesRead: (n: number) => string;
    reputation: string; research: string; yourCart: string; addresses: string; airReadings: string; labelData: string; notFound: string;
  };
}

const EN: SourcesCopy = {
  hint: "Where the data in each answer came from. Shop prices are read from the shops' own sites, so each source shows how fresh it is.",
  empty: "Nothing yet. Ask something and the sources appear here.", noQuestion: "Photo or message", openSite: "Open site", lookups: "Lookups", links: "Pages", technical: "Technical details", failed: "Failed", stale: "old", none: "no data",
  sources: (n) => plural("en", n, { one: "source", other: "sources" }), sitesN: (n) => plural("en", n, { one: "site", other: "sites" }), answers: (n) => plural("en", n, { one: "answer", other: "answers" }), lookupsN: (n) => plural("en", n, { one: "lookup", other: "lookups" }),
  items: (n) => plural("en", n, { one: "item", other: "items" }), pagesN: (n) => plural("en", n, { one: "page", other: "pages" }), matchesN: (n) => plural("en", n, { one: "match", other: "matches" }),
  names: { catalogue: "Store catalogues", register: "State Register", web: "Web", cba: "Central Bank of Armenia", air: "Yerevan air sensors", osm: "OpenStreetMap routing", estimate: "Straight-line estimate", yandex: "Yandex Go", mapbox: "Mapbox", off: "Open Food Facts" },
  w: {
    prices: "Prices", itemsPriced: (n) => `Prices for ${plural("en", n, { one: "item", other: "items" })}`, productSearch: "Product search", productPages: "Product pages and labels", brandCompare: "Brands and prices", locations: "Branch locations",
    rates: "Bank and exchange-point rates", cbaRate: (d) => `Official rate of ${d}`, lookup: "Company lookup", noMatch: "No match", routing: "Distances and travel times", routingEstimate: "Distances estimated, routing was unavailable",
    tariffs: "Published fares", tariffsBuiltIn: "Published fares (saved copy)", traffic: "Live traffic", webResults: (n) => `${plural("en", n, { one: "result", other: "results" })}`, pagesRead: (n) => `${plural("en", n, { one: "page read", other: "pages read" })}`,
    reputation: "Brand reputation", research: "Research report", yourCart: "Your cart", addresses: "Delivery addresses", airReadings: "Air quality readings", labelData: "Label data", notFound: "Not listed"
  },
};

const RU: SourcesCopy = {
  hint: "Откуда взяты данные в каждом ответе. Цены в магазинах читаются с их сайтов, поэтому у каждого источника показана свежесть.",
  empty: "Пока пусто. Задайте вопрос, и здесь появятся источники.", noQuestion: "Фото или сообщение", openSite: "Открыть сайт", lookups: "Запросы", links: "Страницы", technical: "Технические детали", failed: "Ошибка", stale: "устарело", none: "нет данных",
  sources: (n) => plural("ru", n, { one: "источник", few: "источника", many: "источников", other: "источника" }), sitesN: (n) => plural("ru", n, { one: "сайт", few: "сайта", many: "сайтов", other: "сайта" }), answers: (n) => plural("ru", n, { one: "ответ", few: "ответа", many: "ответов", other: "ответа" }),
  lookupsN: (n) => plural("ru", n, { one: "запрос", few: "запроса", many: "запросов", other: "запроса" }), items: (n) => plural("ru", n, { one: "товар", few: "товара", many: "товаров", other: "товара" }),
  pagesN: (n) => plural("ru", n, { one: "страница", few: "страницы", many: "страниц", other: "страницы" }), matchesN: (n) => plural("ru", n, { one: "совпадение", few: "совпадения", many: "совпадений", other: "совпадения" }),
  names: { catalogue: "Каталоги магазинов", register: "Госреестр", web: "Интернет", cba: "Центральный банк Армении", air: "Датчики воздуха Еревана", osm: "Маршруты OpenStreetMap", estimate: "Оценка по прямой", yandex: "Yandex Go", mapbox: "Mapbox", off: "Open Food Facts" },
  w: {
    prices: "Цены", itemsPriced: (n) => `Цены на ${plural("ru", n, { one: "товар", few: "товара", many: "товаров", other: "товара" })}`, productSearch: "Поиск товаров", productPages: "Страницы товаров и этикетки", brandCompare: "Бренды и цены", locations: "Адреса магазинов",
    rates: "Курсы банков и обменных пунктов", cbaRate: (d) => `Официальный курс на ${d}`, lookup: "Проверка компании", noMatch: "Нет совпадений", routing: "Расстояния и время в пути", routingEstimate: "Расстояния оценены, маршруты были недоступны",
    tariffs: "Опубликованные тарифы", tariffsBuiltIn: "Опубликованные тарифы (сохранённая копия)", traffic: "Пробки сейчас", webResults: (n) => plural("ru", n, { one: "результат", few: "результата", many: "результатов", other: "результата" }),
    pagesRead: (n) => `${plural("ru", n, { one: "страница прочитана", few: "страницы прочитаны", many: "страниц прочитано", other: "страницы прочитаны" })}`,
    reputation: "Репутация бренда", research: "Отчёт исследования", yourCart: "Ваша корзина", addresses: "Адреса доставки", airReadings: "Показания качества воздуха", labelData: "Данные с этикетки", notFound: "Нет в базе"
  },
};

const HY: SourcesCopy = {
  hint: "Որտեղից են վերցված տվյալները յուրաքանչյուր պատասխանում։ Խանութների գները կարդացվում են նրանց կայքերից, ուստի ամեն աղբյուրի համար երևում է թարմությունը։",
  empty: "Դեռ ոչինչ չկա։ Հարցրեք որևէ բան, և աղբյուրները կհայտնվեն այստեղ։", noQuestion: "Լուսանկար կամ հաղորդագրություն", openSite: "Բացել կայքը", lookups: "Հարցումներ", links: "Էջեր", technical: "Տեխնիկական մանրամասներ", failed: "Սխալ", stale: "հնացած", none: "տվյալ չկա",
  sources: (n) => plural("hy", n, { one: "աղբյուր", other: "աղբյուր" }), sitesN: (n) => plural("hy", n, { one: "կայք", other: "կայք" }), answers: (n) => plural("hy", n, { one: "պատասխան", other: "պատասխան" }), lookupsN: (n) => plural("hy", n, { one: "հարցում", other: "հարցում" }),
  items: (n) => plural("hy", n, { one: "ապրանք", other: "ապրանք" }), pagesN: (n) => plural("hy", n, { one: "էջ", other: "էջ" }), matchesN: (n) => plural("hy", n, { one: "համընկնում", other: "համընկնում" }),
  names: { catalogue: "Խանութների կատալոգներ", register: "Պետական ռեգիստր", web: "Համացանց", cba: "Հայաստանի կենտրոնական բանկ", air: "Երևանի օդի սենսորներ", osm: "OpenStreetMap երթուղիներ", estimate: "Գնահատում ուղիղ գծով", yandex: "Yandex Go", mapbox: "Mapbox", off: "Open Food Facts" },
  w: {
    prices: "Գներ", itemsPriced: (n) => `Գներ ${plural("hy", n, { one: "ապրանքի", other: "ապրանքի" })} համար`, productSearch: "Ապրանքների որոնում", productPages: "Ապրանքի էջեր և պիտակներ", brandCompare: "Ապրանքանիշեր և գներ", locations: "Մասնաճյուղերի հասցեներ",
    rates: "Բանկերի և փոխանակման կետերի փոխարժեքներ", cbaRate: (d) => `Պաշտոնական փոխարժեք՝ ${d}`, lookup: "Ընկերության ստուգում", noMatch: "Համընկնում չկա", routing: "Հեռավորություններ և ճանապարհի ժամանակ", routingEstimate: "Հեռավորությունները գնահատված են, երթուղիները հասանելի չէին",
    tariffs: "Հրապարակված սակագներ", tariffsBuiltIn: "Հրապարակված սակագներ (պահպանված օրինակ)", traffic: "Խցանումներ հիմա", webResults: (n) => plural("hy", n, { one: "արդյունք", other: "արդյունք" }), pagesRead: (n) => plural("hy", n, { one: "էջ կարդացվեց", other: "էջ կարդացվեց" }),
    reputation: "Ապրանքանիշի հեղինակություն", research: "Հետազոտության հաշվետվություն", yourCart: "Ձեր զամբյուղը", addresses: "Առաքման հասցեներ", airReadings: "Օդի որակի ցուցմունքներ", labelData: "Պիտակի տվյալներ", notFound: "Ցանկում չկա"
  },
};

export const copyFor = (lang: Lang): SourcesCopy => (lang === "ru" ? RU : lang === "hy" ? HY : EN);

export function since(ms: number | null, lang: Lang, now = Date.now()): string | null {
  if (ms == null) return null;
  const diff = Math.round((ms - now) / 1000);
  const abs = Math.abs(diff);
  const rtf = new Intl.RelativeTimeFormat(lang === "hy" ? "hy-AM" : lang, { numeric: "auto", style: "short" });
  if (abs < 90) return rtf.format(0, "second");
  if (abs < 5400) return rtf.format(Math.round(diff / 60), "minute");
  if (abs < 172800) return rtf.format(Math.round(diff / 3600), "hour");
  return rtf.format(Math.round(diff / 86400), "day");
}
