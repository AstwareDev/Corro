import type { Lang } from "./i18n";

export interface AqCopy {
  title: string; sensor: string; away: string; avgCity: string; avg: string; max: string; min: string; last: string; days: string; hours: string;
  worst: string; list: string; sensors: string; pm25: string; pm10: string; temp: string; humidity: string; wind: string; scale: string; source: string;
  history: string; noData: string;
  bands: string[]; advice: string[];
}

export const AQ: Record<Lang, AqCopy> = {
  en: {
    title: "Air quality", sensor: "Sensor", away: "away", avgCity: "City average", avg: "avg", max: "max", min: "min", last: "Last", days: "d", hours: "h",
    worst: "Most polluted places", list: "Sensors", sensors: "sensors", pm25: "PM2.5", pm10: "PM10", temp: "Temperature", humidity: "Humidity", wind: "Wind", scale: "AQI scale",
    source: "Yerevan municipality sensors (gis.yerevan.am), via the Air Quality plugin", history: "AQI over time", noData: "No readings",
    bands: ["Good", "Moderate", "Unhealthy for sensitive groups", "Unhealthy", "Very unhealthy", "Hazardous"],
    advice: ["Air is fine for everyone.", "Fine for most; very sensitive people may notice it.", "Children, older people and anyone with asthma or heart problems should limit long time outdoors.", "Everyone should cut down on strenuous outdoor activity.", "Avoid outdoor exercise; sensitive people should stay in.", "Stay indoors if you can."],
  },
  ru: {
    title: "Качество воздуха", sensor: "Датчик", away: "от вас", avgCity: "Среднее по городу", avg: "сред.", max: "макс.", min: "мин.", last: "За", days: "дн.", hours: "ч",
    worst: "Самые загрязнённые места", list: "Датчики", sensors: "датчиков", pm25: "PM2.5", pm10: "PM10", temp: "Температура", humidity: "Влажность", wind: "Ветер", scale: "Шкала AQI",
    source: "Датчики мэрии Еревана (gis.yerevan.am), через плагин качества воздуха", history: "AQI во времени", noData: "Нет данных",
    bands: ["Хорошо", "Умеренно", "Вредно для чувствительных групп", "Вредно", "Очень вредно", "Опасно"],
    advice: ["Воздух в порядке для всех.", "Нормально для большинства; очень чувствительные люди могут заметить.", "Детям, пожилым и людям с астмой или проблемами сердца лучше меньше быть на улице.", "Всем стоит сократить нагрузки на улице.", "Не занимайтесь спортом на улице; чувствительным лучше остаться дома.", "По возможности оставайтесь дома."],
  },
  hy: {
    title: "Օդի որակ", sensor: "Սենսոր", away: "հեռավորության վրա", avgCity: "Քաղաքի միջինը", avg: "միջ.", max: "առավ.", min: "նվազ.", last: "Վերջին", days: "օր", hours: "ժ",
    worst: "Ամենաաղտոտված վայրերը", list: "Սենսորներ", sensors: "սենսոր", pm25: "PM2.5", pm10: "PM10", temp: "Ջերմաստիճան", humidity: "Խոնավություն", wind: "Քամի", scale: "AQI սանդղակ",
    source: "Երևանի համայնքապետարանի սենսորներ (gis.yerevan.am)՝ օդի որակի պլագինի միջոցով", history: "AQI ժամանակի ընթացքում", noData: "Տվյալներ չկան",
    bands: ["Լավ", "Չափավոր", "Վնասակար զգայուն խմբերի համար", "Վնասակար", "Շատ վնասակար", "Վտանգավոր"],
    advice: ["Օդը բոլորի համար նորմալ է։", "Շատերի համար նորմալ է, շատ զգայուն մարդիկ կարող են նկատել։", "Երեխաները, տարեցները և ասթմա կամ սրտի խնդիր ունեցողները թող պակաս մնան դրսում։", "Բոլորը թող նվազեցնեն ծանր ֆիզիկական ծանրաբեռնվածությունը դրսում։", "Խուսափեք մարզվելուց դրսում, զգայուն մարդիկ թող մնան տանը։", "Հնարավորության դեպքում մնացեք տանը։"],
  },
};

export interface CityCopy {
  cart: string; items: string; total: string; delivery: string; added: string; notInStock: string; onlyLeft: string; empty: string; checkout: string; open: string;
  products: string; results: string; perKg: string; pieces: string; deliveryTo: string; source: string; kg: string; g: string; discount: string;
  cartTitle: string; productsTitle: string; goToCart: string; cartTotal: string; grandTotal: string; each: string;
}

export const CITY: Record<Lang, CityCopy> = {
  en: {
    cart: "yerevan-city.am cart", items: "Items", total: "Cart total", delivery: "Delivery fee", added: "Added to your cart", notInStock: "Not in stock", onlyLeft: "available", empty: "Your cart is empty",
    checkout: "Corro never pays or places orders. Check out on yerevan-city.am or in its app.", open: "Open yerevan-city.am", products: "yerevan-city.am products", results: "results",
    perKg: "per kg", pieces: "pcs", deliveryTo: "Delivery to", source: "yerevan-city.am, via the Yerevan City plugin", kg: "kg", g: "g", discount: "off",
    cartTitle: "Your cart", productsTitle: "Products", goToCart: "Go to cart", cartTotal: "Cart", grandTotal: "Total with delivery", each: "each",
  },
  ru: {
    cart: "Корзина yerevan-city.am", items: "Товары", total: "Итого по корзине", delivery: "Доставка", added: "Добавлено в корзину", notInStock: "Нет в наличии", onlyLeft: "в наличии", empty: "Корзина пуста",
    checkout: "Corro никогда не платит и не оформляет заказы. Оформите заказ на yerevan-city.am или в приложении.", open: "Открыть yerevan-city.am", products: "Товары yerevan-city.am", results: "результатов",
    perKg: "за кг", pieces: "шт.", deliveryTo: "Доставка по адресу", source: "yerevan-city.am, через плагин Yerevan City", kg: "кг", g: "г", discount: "скидка",
    cartTitle: "Ваша корзина", productsTitle: "Товары", goToCart: "Перейти в корзину", cartTotal: "Корзина", grandTotal: "Итого с доставкой", each: "за шт.",
  },
  hy: {
    cart: "yerevan-city.am զամբյուղ", items: "Ապրանքներ", total: "Զամբյուղի գումարը", delivery: "Առաքում", added: "Ավելացվեց զամբյուղ", notInStock: "Առկա չէ", onlyLeft: "առկա է", empty: "Զամբյուղը դատարկ է",
    checkout: "Corro-ն երբեք չի վճարում և պատվեր չի ձևակերպում։ Ավարտեք պատվերը yerevan-city.am-ում կամ հավելվածում։", open: "Բացել yerevan-city.am", products: "yerevan-city.am ապրանքներ", results: "արդյունք",
    perKg: "կգ-ի գին", pieces: "հատ", deliveryTo: "Առաքում", source: "yerevan-city.am՝ Yerevan City պլագինի միջոցով", kg: "կգ", g: "գ", discount: "զեղչ",
    cartTitle: "Ձեր զամբյուղը", productsTitle: "Ապրանքներ", goToCart: "Գնալ զամբյուղ", cartTotal: "Զամբյուղ", grandTotal: "Ընդամենը առաքումով", each: "հատը",
  },
};

export interface CityActionCopy {
  signInTitle: string; signInHint: string; phonePh: string; sendCode: string; sending: string; codeSent: string; codePh: string; confirm: string; confirming: string; back: string;
  signedIn: string; account: string; signInNeeded: string; addToCart: string; adding: string; addedN: string; missingN: string; failedN: string; cartNow: string; openCart: string;
  unreachable: string; needPlugin: string; retry: string;
}
export const CITY_ACTION: Record<Lang, CityActionCopy> = {
  en: {
    signInTitle: "Sign in to yerevan-city.am", signInHint: "One-time SMS code. Your phone number and the code go straight to yerevan-city.am, not through the assistant.", phonePh: "+374 41 234567", sendCode: "Send code", sending: "Sending…", codeSent: "Code sent to", codePh: "SMS code", confirm: "Confirm", confirming: "Checking…", back: "Change number",
    signedIn: "Signed in", account: "Account", signInNeeded: "Not signed in", addToCart: "Add to my Yerevan City cart", adding: "Adding to your cart…", addedN: "added to your Yerevan City cart", missingN: "not in stock, skipped", failedN: "could not be added", cartNow: "Cart now", openCart: "Open yerevan-city.am",
    unreachable: "The Corro server is not reachable.", needPlugin: "Connect the Yerevan City plugin first.", retry: "Try again",
  },
  ru: {
    signInTitle: "Вход в yerevan-city.am", signInHint: "Одноразовый код по SMS. Номер телефона и код идут сразу в yerevan-city.am, не через ассистента.", phonePh: "+374 41 234567", sendCode: "Отправить код", sending: "Отправка…", codeSent: "Код отправлен на", codePh: "Код из SMS", confirm: "Подтвердить", confirming: "Проверка…", back: "Изменить номер",
    signedIn: "Вход выполнен", account: "Аккаунт", signInNeeded: "Вход не выполнен", addToCart: "Добавить в мою корзину Yerevan City", adding: "Добавляю в корзину…", addedN: "добавлено в вашу корзину Yerevan City", missingN: "нет в наличии, пропущено", failedN: "не удалось добавить", cartNow: "Сейчас в корзине", openCart: "Открыть yerevan-city.am",
    unreachable: "Сервер Corro недоступен.", needPlugin: "Сначала подключите плагин Yerevan City.", retry: "Повторить",
  },
  hy: {
    signInTitle: "Մուտք yerevan-city.am", signInHint: "Միանգամյա SMS կոդ։ Ձեր հեռախոսահամարը և կոդը գնում են ուղիղ yerevan-city.am-ին, ոչ թե օգնականի միջով։", phonePh: "+374 41 234567", sendCode: "Ուղարկել կոդը", sending: "Ուղարկվում է…", codeSent: "Կոդն ուղարկվեց", codePh: "SMS կոդ", confirm: "Հաստատել", confirming: "Ստուգվում է…", back: "Փոխել համարը",
    signedIn: "Մուտք է արված", account: "Հաշիվ", signInNeeded: "Մուտք արված չէ", addToCart: "Ավելացնել իմ Yerevan City զամբյուղում", adding: "Ավելացվում է զամբյուղ…", addedN: "ավելացվեց ձեր Yerevan City զամբյուղում", missingN: "առկա չէ, բաց թողնվեց", failedN: "չհաջողվեց ավելացնել", cartNow: "Զամբյուղում հիմա", openCart: "Բացել yerevan-city.am",
    unreachable: "Corro սերվերը հասանելի չէ։", needPlugin: "Նախ միացրեք Yerevan City պլագինը։", retry: "Կրկին փորձել",
  },
};
