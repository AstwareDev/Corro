export type Lang = "en" | "ru" | "hy";
export const LANGS: { id: Lang; label: string; flag: string }[] = [
  { id: "en", label: "English", flag: "/flags/en.svg" },
  { id: "ru", label: "Русский", flag: "/flags/ru.svg" },
  { id: "hy", label: "Հայերեն", flag: "/flags/hy.svg" },
];

type Dict = {
  newChat: string; search: string; plugins: string; searchPlaceholder: string; history: string; historyEmpty: string; noResults: string;
  tagline: string; placeholder: string; send: string; stop: string; thinking: string; thinkingOn: string;
  sources: string; sourcesEmpty: string; sourcesHint: string; asOf: string; deleteAll: string; deleteConfirm: string;
  copy: string; copied: string; listen: string; stopListening: string; voiceError: string; serverDown: string; retry: string; theme: string; language: string;
  suggestions: { title: string; prompt: string; icon: string }[];
  m: {
    speedInfo: string; speedSub: string; speedRowSpeed: string; speedRowAccuracy: string; speedRowVersion: string; speedRowHost: string;
    speedTimeStandard: string; speedTimeUltra: string; speedAccStandard: string; speedAccUltra: string; speedVerStandard: string; speedVerUltra: string; speedFoot: string;
    speed: string; standard: string; standardHint: string; ultrafast: string; ultrafastHint: string; unavailable: string;
    thinking: string; off: string; low: string; high: string; max: string; offHint: string; usage: string; maxWarn: string;
    research: string; researchHint: string;
    settings: string; general: string; model: string; data: string; about: string; defaultsHint: string; languageHint: string;
    dataHint: string; deleteAllHint: string; aboutText: string; close: string;
    searchChats: string; recents: string; actions: string; del: string; more: string; open: string; navigate: string;
    today: string; yesterday: string; week: string; month: string; older: string; collapse: string; expand: string;
    noConv: string; workedFor: string; workingFor: string; step: string; steps: string; disclaimer: string;
    localOnly: string; searchSettings: string; noSettings: string; speedHint: string; thinkingHint: string; mascot: string; mascotHint: string; suggestTitle: string; suggestHint: string;
    ctxTimeTitle: string; ctxTimeHint: string; ctxLocTitle: string; ctxLocHint: string; ctxLocBlocked: string; ctxSentTitle: string; ctxNone: string; ctxNoPos: string;
    historyTitle: string; pricesTitle: string; pricesHint: string; sourcesTitle: string; yourSetup: string; answers: string; privacy: string;
  };
  steps: Record<string, string>;
  card: {
    cheapestStore: string; split: string; saving: string; noSaving: string; trip: string; assumptions: string; buy: string; items: string;
    missing: string; notFound: string; brands: string; reputation: string; notChecked: string; noInfo: string; stores: string; products: string;
    from: string; bestRate: string; net: string; open: string; closed: string; hoursUnknown: string; vsCentral: string; trip2: string;
    registerFacts: string; status: string; registered: string; taxId: string; disclaimer: string; nearest: string; away: string; label: string; matches: string; sendTaxId: string;
    basket: string; product: string; cheapestPerStore: string; sameProduct: string; details: string; labelNone: string; webNote: string; show: string; hide: string;
    webUnavailable: string; webNone: string; webPages: string; webCaveat: string; cached: string;
    taxiRide: string; taxiFrom: string; taxiBusy: string; taxiOpen: string; taxiNote: string; km: string; min: string; straightLine: string;
    taxiClass: Record<string, string>; taxiFromLabel: string; taxiToLabel: string; taxiOutside: string; taxiEstimate: string; taxiLikely: string; taxiBasisPrior: string; taxiBasisN: string; taxiRealPrices: string;
    taxiUsual: string; taxiVsUsual: string; taxiTraffic: string; taxiLight: string; taxiModerate: string; taxiHeavy: string; taxiNoTraffic: string;
    taxiLive: string; taxiCarIn: string; taxiHow: string; taxiPrev: string; taxiNext: string; taxiNoTrafficShort: string; taxiInfoBase: string; taxiInfoMin: string; taxiInfoMultiplier: string; taxiShortNote: string; taxiTariffs: string;
    taxiReport: string; taxiPricePh: string; taxiSend: string; taxiThanks: string; taxiReportFail: string; taxiReportPrivacy: string; taxiLiveNote: string;
    shoppingList: string; listTotal: string; toolInput: string; toolOutput: string;
    cheapest: string; bestLabel: string; lowest: string; statusActive: string; statusInactive: string; statusOther: string; done: string; youPay: string; showAll: string; showLess: string; moreInfo: string; viaWeb: string; source: string; address: string; regActive: string; worthKnowing: string; yearsShort: string; comparedPer: string; cheapestPer: string; showResults: string; per: string;
  };
  food: { nutriscore: string; noScore: string; nova: string[]; per100: string; fat: string; saturatedFat: string; sugars: string; salt: string; level: { low: string; moderate: string; high: string }; energy: string; protein: string; carbs: string; fiber: string; contains: string; additives: string; labels: string; ingredients: string; source: string; view: string };
  s: {
    attach: string; attachHint: string; attachMax: string; attachFail: string; removePhoto: string; photoPrompt: string; dropHere: string;
    answerPh: string; orType: string; typeBelow: string;
  };
};

const en: Dict = {
  newChat: "New chat", search: "Search", plugins: "Plugins", searchPlaceholder: "Search chats", history: "Chats", historyEmpty: "Your chats will appear here.", noResults: "Nothing found",
  tagline: "Make every dram go further.", placeholder: "Ask Corro: groceries, exchange rates, a company check…", send: "Send", stop: "Stop", thinking: "Thinking", thinkingOn: "Deep thinking",
  sources: "Sources", sourcesEmpty: "Nothing yet", sourcesHint: "Where the data in each answer came from.", asOf: "prices as of", deleteAll: "Delete all chats", deleteConfirm: "Delete all chats from this device?",
  copy: "Copy", copied: "Copied", listen: "Read aloud", stopListening: "Stop", voiceError: "Voice unavailable", serverDown: "Can’t reach the Corro server right now. Please try again in a moment.", retry: "Try again", theme: "Theme", language: "Language",
  suggestions: [
    { title: "Cheapest groceries", prompt: "Milk 2 L, bread, sunflower oil 1 L, butter 200 g, chicken 1.5 kg and rice 1 kg: where is it cheapest? I'm in Arabkir.", icon: "basket" },
    { title: "Change $200 into dram", prompt: "Where is the best place to change $200 into dram? I'm in Arabkir and I'll take a taxi.", icon: "exchange" },
    { title: "Which eggs to buy?", prompt: "I need eggs. Which ones should I buy?", icon: "egg" },
    { title: "Check a company", prompt: "Check this company before I pay them: UCOM", icon: "building" },
    { title: "Best coffee for the price", prompt: "Which ground coffee is the best value right now?", icon: "coffee" },
    { title: "Sell 300 euros", prompt: "Where can I sell 300 euros for the most dram today? I'm in Kentron.", icon: "euro" },
    { title: "Good, cheap sunflower oil", prompt: "Which sunflower oil brand is good and cheap?", icon: "oil" },
    { title: "Supermarkets near me", prompt: "Which supermarkets are closest to Komitas Avenue?", icon: "store" },
  ],
  m: {
    speed: "Speed", standard: "Standard", standardHint: "Heavily quantized, 20-60 s", ultrafast: "Ultrafast", ultrafastHint: "Original model, 5-15 s", unavailable: "Not set up on this server", speedInfo: "About the speed modes", speedSub: "Same model, two builds.", speedRowSpeed: "Speed", speedRowAccuracy: "Accuracy", speedRowVersion: "Version", speedRowHost: "Runs on", speedTimeStandard: "20-60 s", speedTimeUltra: "5-15 s", speedAccStandard: "Lower", speedAccUltra: "Best", speedVerStandard: "Heavily compressed", speedVerUltra: "Original", speedFoot: "Standard is heavily quantized: the model is shrunk hard to run cheaper, so it can be noticeably less accurate on hard questions.",
    thinking: "Thinking", off: "Off", low: "Low", high: "High", max: "Max", offHint: "Fastest, fine for most questions", usage: "usage", maxWarn: "Rarely needed. Slow and costly.",
    research: "Research", researchHint: "Checks more brands and stores, longer answer",
    settings: "Settings", general: "General", model: "Model", data: "Privacy", about: "About", defaultsHint: "Used for every new message. You can also change them in the prompt bar.", languageHint: "Language of the app. Corro answers in the language you write in.",
    dataHint: "Chats are stored only in this browser. Nothing is kept on the server.", deleteAllHint: "Removes every chat from this device. This cannot be undone.", aboutText: "Corro compares prices in Parma, SAS Market and Yerevan City, exchange rates from rate.am and the Central Bank, and facts from the State Register. Every number comes from these sources, never from the AI's memory.", close: "Close",
    searchChats: "Search chats", recents: "Recents", actions: "Actions", del: "Delete", more: "More", open: "Open", navigate: "Move",
    today: "Today", yesterday: "Yesterday", week: "Previous 7 days", month: "Previous 30 days", older: "Older", collapse: "Collapse sidebar", expand: "Expand sidebar",
    noConv: "No conversations found", workedFor: "Worked for", workingFor: "Working for", step: "step", steps: "steps", disclaimer: "Corro can be wrong. Verify anything that matters.",
    localOnly: "Local only", suggestTitle: "Prompt suggestions", suggestHint: "After Corro answers, show a suggested follow-up in the prompt bar. Press Tab to use it. The last few messages are sent to the model host to write it.", mascot: "Mascot", mascotHint: "Show the little Corro on the prompt bar. Drag it around and let it drop.", searchSettings: "Search", noSettings: "No settings match", speedHint: "Which server answers. Ultrafast runs the same model, faster.", thinkingHint: "How long Corro reasons before it answers.",
    ctxTimeTitle: "Date, time and language", ctxTimeHint: "Sends your time zone and app language with each message, so Corro knows if it is morning or late night and what is open now. Nothing is stored.", ctxLocTitle: "Approximate location", ctxLocHint: "Sends your position, rounded to about 100 m, so Corro can find stores, exchange points and taxis near you without asking. Your browser asks for permission first. It is passed to the AI model and to map services (OpenStreetMap) to answer, and Corro does not store it.", ctxLocBlocked: "Your browser blocked location for this site. Allow it in the address bar (lock icon), or turn this off.", ctxSentTitle: "Sent with your next message", ctxNone: "Nothing. Corro will not know the time or where you are.", ctxNoPos: "location: waiting for the browser",
    historyTitle: "Chat history", pricesTitle: "Price updates", pricesHint: "Store prices are refreshed automatically every 3 days.", sourcesTitle: "Data sources", yourSetup: "Your setup", answers: "Answers", privacy: "Privacy",
  },
  steps: {
    compare_basket: "Pricing your basket in 3 stores", find_product: "Searching all products", product_details: "Reading the label", food_facts: "Checking Open Food Facts", best_exchange_rate: "Comparing exchange rates",
    nearest_stores: "Finding nearest stores", company_lookup: "Looking up the State Register", browse_category: "Comparing brands and checking the web", brand_reputation: "Checking the brand on the web",
    web_search: "Searching the web", web_extract: "Reading web pages", web_crawl: "Reading a website", web_map: "Mapping a website", web_research: "Researching the web",
    aqi__get_nearest_sensor: "Finding the nearest air sensor", aqi__get_device_current: "Reading an air sensor", aqi__get_all_devices: "Reading all air sensors", aqi__get_devices_by_aqi: "Filtering air sensors", aqi__get_device_history: "Reading air quality history", aqi__get_city_average: "Averaging city air quality", aqi__get_worst_locations: "Finding the most polluted places", aqi__get_historical_trend: "Reading the air quality trend",
    ycity__request_login_code: "Sending a yerevan-city.am login code", ycity__confirm_login_code: "Signing in to yerevan-city.am", ycity__search_products: "Searching yerevan-city.am", ycity__list_addresses: "Reading your delivery addresses", ycity__add_to_cart: "Adding to your cart", ycity__remove_from_cart: "Removing from your cart", ycity__get_cart: "Reading your cart",
    taxi_price: "Estimating the taxi fare", show_widget: "Preparing a widget",
  },
  card: {
    cheapestStore: "Cheapest single store", split: "Cheapest split", saving: "You save", noSaving: "One store is already the cheapest", trip: "Trip", assumptions: "Assumptions", buy: "What to buy where", items: "items",
    missing: "Missing", notFound: "Not found", brands: "Brands", reputation: "Web reputation", notChecked: "Not checked", noInfo: "No clear info found", stores: "Stores", products: "products",
    from: "from", bestRate: "Best rate", net: "You get", open: "Open now", closed: "Closed now", hoursUnknown: "Hours unknown", vsCentral: "vs Central Bank", trip2: "trip",
    registerFacts: "State Register facts", status: "Status", registered: "Registered", taxId: "Tax ID", disclaimer: "The register shows legal facts only. It cannot tell if a business is honest.", nearest: "Nearest branches", away: "away", label: "Label", matches: "matches in the register", sendTaxId: "Send the tax ID from the invoice or contract to see the exact company.",
    basket: "Basket", product: "Product", cheapestPerStore: "Cheapest in each store", sameProduct: "Same product in several stores", details: "Label details", labelNone: "The store shows no label data", webNote: "Web summaries, not lab tests. Missing info is not a bad sign.", show: "Show", hide: "Hide", webUnavailable: "Web unavailable", webNone: "Nothing useful found", webPages: "pages", webCaveat: "Text from the open web. It may be wrong or out of date.", cached: "saved copy", taxiRide: "Taxi ride", taxiClass: { start: "Start", business: "Comfort", comfortplus: "Comfort+", standart: "Electro", vip: "Business", ultimate: "Premier", minivan: "Minivan" }, taxiPrev: "Previous classes", taxiNext: "More classes", taxiNoTrafficShort: "No live traffic data", taxiFromLabel: "From", taxiToLabel: "To", taxiOutside: "outside the city", taxiEstimate: "Estimated price", taxiLikely: "most likely", taxiBasisPrior: "from public fare reports, not yet calibrated", taxiBasisN: "based on", taxiRealPrices: "real prices",
    taxiTraffic: "Traffic now", taxiUsual: "about usual", taxiVsUsual: "vs usual", taxiLight: "lighter than usual", taxiModerate: "busier than usual", taxiHeavy: "much busier than usual", taxiNoTraffic: "No live traffic data: the time assumes empty roads",
    taxiLive: "Live price from Yandex", taxiCarIn: "car in", taxiHow: "How this is calculated", taxiInfoBase: "Published rates for this exact route:", taxiInfoMin: "minimum", taxiInfoMultiplier: "Yandex adds a demand surcharge to the minimum and a small multiplier to the ride. Nobody outside the app can see them, so we learn them from real prices reported here. Busy hours can cost more.", taxiShortNote: "On very short trips Yandex's own route and pickup point change the price a lot.", taxiTariffs: "Rates read from taxi.yandex.com, valid until",
    taxiReport: "Saw the real price in Yandex Go? Tell us.", taxiPricePh: "price in ֏", taxiSend: "Send", taxiThanks: "Thanks. Estimates get more accurate with every real price.", taxiReportFail: "Could not send it. Check the price and try again.", taxiReportPrivacy: "Only the distance, minutes and price are saved, never the addresses.", taxiLiveNote: "Price and car arrival from Yandex's official price API. It can differ with demand and taxi availability.",
    taxiFrom: "from", taxiBusy: "Base fare. In busy times the real price can be several times higher.", taxiOpen: "Open in Yandex Go", taxiNote: "Base fare from Yandex Go's published rates. Only the Yandex Go app shows the real price.", km: "km", min: "min", straightLine: "straight-line estimate", shoppingList: "Shopping list", listTotal: "Total", toolInput: "Input", toolOutput: "Output",
    cheapest: "Cheapest", bestLabel: "Best", lowest: "Lowest", statusActive: "Active", statusInactive: "Not active", statusOther: "Status unclear", done: "done", youPay: "You pay", showAll: "Show all", showLess: "Show less", moreInfo: "More", viaWeb: "From the web", source: "Source", address: "Address", regActive: "Registered, no liquidation recorded", worthKnowing: "Worth knowing", yearsShort: "yrs", comparedPer: "Compared per", cheapestPer: "Cheapest per", showResults: "Show results", per: "per",
  },
  food: { nutriscore: "Nutri-Score", noScore: "No Nutri-Score yet", nova: ["Unprocessed", "Processed culinary ingredient", "Processed", "Ultra-processed"], per100: "Per 100 g", fat: "Fat", saturatedFat: "Saturated fat", sugars: "Sugars", salt: "Salt", level: { low: "Low", moderate: "Moderate", high: "High" }, energy: "Energy", protein: "Protein", carbs: "Carbs", fiber: "Fiber", contains: "Contains", additives: "Additives", labels: "Labels", ingredients: "Ingredients", source: "Community data from Open Food Facts. Recipes vary by country, so check the pack.", view: "View on Open Food Facts" },
  s: {
    attach: "Attach photos", attachHint: "Receipt, shopping list or bill", attachMax: "Up to 3 photos", attachFail: "Couldn't read that photo. Try a JPG or PNG.", removePhoto: "Remove photo", photoPrompt: "Here's a photo. Help me save money with it.", dropHere: "Drop photos to attach",
    answerPh: "Type your answer…", orType: "Tap an answer or type your own below.", typeBelow: "Type your answer below.",
  },
};

const ru: Dict = {
  newChat: "Новый чат", search: "Поиск", plugins: "Плагины", searchPlaceholder: "Поиск по чатам", history: "Чаты", historyEmpty: "Здесь появятся ваши чаты.", noResults: "Ничего не найдено",
  tagline: "Пусть каждый драм работает лучше.", placeholder: "Спросите Corro: продукты, курсы валют, проверка компании…", send: "Отправить", stop: "Стоп", thinking: "Думает", thinkingOn: "Глубокое мышление",
  sources: "Источники", sourcesEmpty: "Пока пусто", sourcesHint: "Откуда взяты данные в каждом ответе.", asOf: "цены на", deleteAll: "Удалить все чаты", deleteConfirm: "Удалить все чаты с этого устройства?",
  copy: "Копировать", copied: "Скопировано", listen: "Озвучить", stopListening: "Остановить", voiceError: "Озвучка недоступна", serverDown: "Сейчас нет связи с сервером Corro. Попробуйте ещё раз чуть позже.", retry: "Повторить", theme: "Тема", language: "Язык",
  suggestions: [
    { title: "Где дешевле продукты", prompt: "Молоко 2 л, хлеб, подсолнечное масло 1 л, сливочное масло 200 г, курица 1,5 кг и рис 1 кг: где дешевле всего? Я в Арабкире.", icon: "basket" },
    { title: "Обменять $200 на драмы", prompt: "Где лучше всего обменять $200 на драмы? Я в Арабкире, поеду на такси.", icon: "exchange" },
    { title: "Какие яйца купить?", prompt: "Мне нужны яйца. Какие лучше купить?", icon: "egg" },
    { title: "Проверить компанию", prompt: "Проверь эту компанию, прежде чем я заплачу: UCOM", icon: "building" },
    { title: "Лучший кофе за свои деньги", prompt: "Какой молотый кофе сейчас самый выгодный?", icon: "coffee" },
    { title: "Продать 300 евро", prompt: "Где сегодня выгоднее всего продать 300 евро за драмы? Я в Кентроне.", icon: "euro" },
    { title: "Хорошее и недорогое масло", prompt: "Какое подсолнечное масло хорошее и недорогое?", icon: "oil" },
    { title: "Супермаркеты рядом", prompt: "Какие супермаркеты ближе всего к проспекту Комитаса?", icon: "store" },
  ],
  m: {
    speed: "Скорость", standard: "Стандарт", standardHint: "Сильно квантизованная, 20-60 с", ultrafast: "Сверхбыстро", ultrafastHint: "Оригинальная модель, 5-15 с", unavailable: "Не настроено на этом сервере", speedInfo: "О режимах скорости", speedSub: "Одна модель, две версии.", speedRowSpeed: "Скорость", speedRowAccuracy: "Точность", speedRowVersion: "Версия", speedRowHost: "Работает на", speedTimeStandard: "20-60 с", speedTimeUltra: "5-15 с", speedAccStandard: "Ниже", speedAccUltra: "Лучшая", speedVerStandard: "Сильно сжатая", speedVerUltra: "Оригинал", speedFoot: "Стандартный режим сильно квантизован: модель сильно сжата ради дешевизны, поэтому на сложных вопросах может быть заметно менее точным.",
    thinking: "Мышление", off: "Выкл", low: "Низкое", high: "Высокое", max: "Макс", offHint: "Быстрее всего, подходит для большинства вопросов", usage: "расход", maxWarn: "Нужно редко. Медленно и дорого.",
    research: "Исследование", researchHint: "Проверяет больше брендов и магазинов, ответ длиннее",
    settings: "Настройки", general: "Общие", model: "Модель", data: "Конфиденциальность", about: "О Corro", defaultsHint: "Применяется к каждому новому сообщению. Их можно менять и в строке ввода.", languageHint: "Язык приложения. Corro отвечает на языке вашего сообщения.",
    dataHint: "Чаты хранятся только в этом браузере. На сервере ничего не сохраняется.", deleteAllHint: "Удаляет все чаты с этого устройства. Отменить нельзя.", aboutText: "Corro сравнивает цены в Parma, SAS Market и Yerevan City, курсы rate.am и Центробанка, а также данные Госреестра. Каждое число берётся из этих источников, а не из памяти ИИ.", close: "Закрыть",
    searchChats: "Поиск по чатам", recents: "Недавние", actions: "Действия", del: "Удалить", more: "Ещё", open: "Открыть", navigate: "Выбор",
    today: "Сегодня", yesterday: "Вчера", week: "Последние 7 дней", month: "Последние 30 дней", older: "Ранее", collapse: "Свернуть панель", expand: "Развернуть панель",
    noConv: "Разговоры не найдены", workedFor: "Работал", workingFor: "Работает", step: "шаг", steps: "шагов", disclaimer: "Corro может ошибаться. Проверяйте важное.",
    localOnly: "Только на устройстве", suggestTitle: "Подсказки запросов", suggestHint: "После ответа Corro показывает в строке ввода подсказку для следующего вопроса. Tab — вставить. Чтобы её написать, последние сообщения уходят на сервер модели.", mascot: "Маскот", mascotHint: "Маленький Corro на строке ввода. Его можно взять и бросить.", searchSettings: "Поиск", noSettings: "Ничего не найдено", speedHint: "Какой сервер отвечает. Сверхбыстро — та же модель, быстрее.", thinkingHint: "Сколько Corro думает перед ответом.",
    ctxTimeTitle: "Дата, время и язык", ctxTimeHint: "Отправляет ваш часовой пояс и язык приложения с каждым сообщением, чтобы Corro знал, утро сейчас или поздняя ночь и что открыто. Ничего не сохраняется.", ctxLocTitle: "Примерное местоположение", ctxLocHint: "Отправляет вашу позицию с точностью около 100 м, чтобы Corro находил магазины, обменники и такси рядом, не переспрашивая. Сначала браузер спросит разрешение. Передаётся модели ИИ и картографическим сервисам (OpenStreetMap), чтобы ответить; Corro её не хранит.", ctxLocBlocked: "Браузер заблокировал геолокацию для этого сайта. Разрешите её в адресной строке (значок замка) или отключите эту опцию.", ctxSentTitle: "Уйдёт с вашим следующим сообщением", ctxNone: "Ничего. Corro не узнает ни время, ни где вы.", ctxNoPos: "геолокация: ждём браузер",
    historyTitle: "История чатов", pricesTitle: "Обновление цен", pricesHint: "Цены магазинов обновляются автоматически каждые 3 дня.", sourcesTitle: "Источники данных", yourSetup: "Ваши настройки", answers: "Ответы", privacy: "Конфиденциальность",
  },
  steps: {
    compare_basket: "Считаю корзину в 3 магазинах", find_product: "Ищу по всем товарам", product_details: "Читаю этикетку", food_facts: "Проверяю Open Food Facts", best_exchange_rate: "Сравниваю курсы",
    nearest_stores: "Ищу ближайшие магазины", company_lookup: "Проверяю в Госреестре", browse_category: "Сравниваю бренды и проверяю в сети", brand_reputation: "Проверяю бренд в сети",
    web_search: "Ищу в интернете", web_extract: "Читаю страницы", web_crawl: "Читаю сайт", web_map: "Изучаю структуру сайта", web_research: "Исследую в интернете",
    aqi__get_nearest_sensor: "Ищу ближайший датчик воздуха", aqi__get_device_current: "Читаю датчик воздуха", aqi__get_all_devices: "Читаю все датчики воздуха", aqi__get_devices_by_aqi: "Фильтрую датчики воздуха", aqi__get_device_history: "Читаю историю качества воздуха", aqi__get_city_average: "Считаю среднее качество воздуха", aqi__get_worst_locations: "Ищу самые загрязнённые места", aqi__get_historical_trend: "Читаю тренд качества воздуха",
    ycity__request_login_code: "Отправляю код входа yerevan-city.am", ycity__confirm_login_code: "Вхожу в yerevan-city.am", ycity__search_products: "Ищу на yerevan-city.am", ycity__list_addresses: "Читаю адреса доставки", ycity__add_to_cart: "Добавляю в корзину", ycity__remove_from_cart: "Убираю из корзины", ycity__get_cart: "Читаю корзину",
    taxi_price: "Оцениваю стоимость такси", show_widget: "Готовлю виджет",
  },
  card: {
    cheapestStore: "Самый дешёвый магазин", split: "Самый дешёвый вариант с разделением", saving: "Экономия", noSaving: "Один магазин уже самый дешёвый", trip: "Дорога", assumptions: "Допущения", buy: "Что и где купить", items: "позиций",
    missing: "Нет в наличии", notFound: "Не найдено", brands: "Бренды", reputation: "Репутация в сети", notChecked: "Не проверено", noInfo: "Ясной информации нет", stores: "Магазины", products: "товаров",
    from: "от", bestRate: "Лучший курс", net: "Вы получите", open: "Открыто", closed: "Закрыто", hoursUnknown: "Часы неизвестны", vsCentral: "к курсу ЦБ", trip2: "дорога",
    registerFacts: "Данные Госреестра", status: "Статус", registered: "Зарегистрирована", taxId: "ИНН", disclaimer: "Реестр показывает только юридические факты. Он не может сказать, честен ли бизнес.", nearest: "Ближайшие филиалы", away: "до", label: "Состав", matches: "совпадений в реестре", sendTaxId: "Пришлите ИНН из счёта или договора, чтобы увидеть точную компанию.",
    basket: "Корзина", product: "Товар", cheapestPerStore: "Самое дешёвое в каждом магазине", sameProduct: "Один товар в нескольких магазинах", details: "Данные с этикетки", labelNone: "Магазин не показывает данных с этикетки", webNote: "Сводки из интернета, не лабораторные тесты. Отсутствие информации не плохой знак.", show: "Показать", hide: "Скрыть", webUnavailable: "Сеть недоступна", webNone: "Ничего полезного не найдено", webPages: "страниц", webCaveat: "Текст из открытого интернета. Он может быть неверным или устаревшим.", cached: "сохранённая копия", taxiRide: "Поездка на такси", taxiClass: { start: "Старт", business: "Комфорт", comfortplus: "Комфорт+", standart: "Электро", vip: "Business", ultimate: "Premier", minivan: "Минивэн" }, taxiPrev: "Предыдущие классы", taxiNext: "Ещё классы", taxiNoTrafficShort: "Нет данных о пробках", taxiFromLabel: "Откуда", taxiToLabel: "Куда", taxiOutside: "за городом", taxiEstimate: "Ожидаемая цена", taxiLikely: "скорее всего", taxiBasisPrior: "по открытым данным о ценах, ещё не откалибровано", taxiBasisN: "на основе", taxiRealPrices: "реальных цен",
    taxiTraffic: "Пробки сейчас", taxiUsual: "как обычно", taxiVsUsual: "к обычному", taxiLight: "свободнее обычного", taxiModerate: "загруженнее обычного", taxiHeavy: "намного загруженнее обычного", taxiNoTraffic: "Нет данных о пробках: время считается по пустым дорогам",
    taxiLive: "Актуальная цена от Яндекса", taxiCarIn: "машина через", taxiHow: "Как это считается", taxiInfoBase: "Опубликованные тарифы для этого маршрута:", taxiInfoMin: "минимум", taxiInfoMultiplier: "Яндекс добавляет надбавку за спрос к минимальной цене и небольшой множитель к поездке. Снаружи приложения их не видно, поэтому мы учимся на реальных ценах, которые сообщают здесь. В час пик может быть дороже.", taxiShortNote: "На очень коротких поездках цену сильно меняют маршрут Яндекса и точка подачи.", taxiTariffs: "Тарифы с taxi.yandex.com, действуют до",
    taxiReport: "Видели реальную цену в Яндекс Go? Сообщите.", taxiPricePh: "цена в ֏", taxiSend: "Отправить", taxiThanks: "Спасибо. Оценки становятся точнее с каждой реальной ценой.", taxiReportFail: "Не удалось отправить. Проверьте цену и повторите.", taxiReportPrivacy: "Сохраняются только расстояние, минуты и цена, адреса никогда.", taxiLiveNote: "Цена и подача машины из официального API цен Яндекса. Может отличаться из-за спроса и наличия машин.",
    taxiFrom: "от", taxiBusy: "Базовый тариф. В часы высокого спроса реальная цена может быть в несколько раз выше.", taxiOpen: "Открыть в Яндекс Go", taxiNote: "Базовый тариф по опубликованным ценам Яндекс Go. Реальную цену покажет только приложение.", km: "км", min: "мин", straightLine: "оценка по прямой", shoppingList: "Список покупок", listTotal: "Итого", toolInput: "Запрос", toolOutput: "Ответ",
    cheapest: "Дешевле всего", bestLabel: "Лучший", lowest: "Минимум", statusActive: "Действует", statusInactive: "Не действует", statusOther: "Статус неясен", done: "готово", youPay: "Вы заплатите", showAll: "Показать все", showLess: "Свернуть", moreInfo: "Подробнее", viaWeb: "Из интернета", source: "Источник", address: "Адрес", regActive: "Зарегистрирована, ликвидация не зафиксирована", worthKnowing: "Стоит знать", yearsShort: "л.", comparedPer: "Сравнение за", cheapestPer: "Дешевле всего за", showResults: "Показать результаты", per: "за",
  },
  food: { nutriscore: "Nutri-Score", noScore: "Nutri-Score пока нет", nova: ["Без обработки", "Кулинарный ингредиент", "Переработанный", "Ультрапереработанный"], per100: "На 100 г", fat: "Жиры", saturatedFat: "Насыщенные жиры", sugars: "Сахара", salt: "Соль", level: { low: "Мало", moderate: "Умеренно", high: "Много" }, energy: "Энергия", protein: "Белки", carbs: "Углеводы", fiber: "Клетчатка", contains: "Содержит", additives: "Добавки", labels: "Отметки", ingredients: "Состав", source: "Данные сообщества Open Food Facts. Рецептуры различаются по странам, проверьте упаковку.", view: "Открыть в Open Food Facts" },
  s: {
    attach: "Прикрепить фото", attachHint: "Чек, список покупок или счёт", attachMax: "До 3 фото", attachFail: "Не удалось прочитать фото. Попробуйте JPG или PNG.", removePhoto: "Убрать фото", photoPrompt: "Вот фото. Помоги сэкономить с его помощью.", dropHere: "Перетащите фото сюда",
    answerPh: "Напишите ответ…", orType: "Выберите ответ или напишите свой ниже.", typeBelow: "Напишите ответ ниже.",
  },
};

const hy: Dict = {
  newChat: "Նոր զրույց", search: "Որոնել", plugins: "Պլագիններ", searchPlaceholder: "Որոնել զրույցներում", history: "Զրույցներ", historyEmpty: "Ձեր զրույցները կհայտնվեն այստեղ։", noResults: "Ոչինչ չգտնվեց",
  tagline: "Թող յուրաքանչյուր դրամ ավելի հեռու գնա։", placeholder: "Հարցրեք Corro-ին՝ մթերք, փոխարժեք, ընկերության ստուգում…", send: "Ուղարկել", stop: "Կանգնեցնել", thinking: "Մտածում է", thinkingOn: "Խորը մտածողություն",
  sources: "Աղբյուրներ", sourcesEmpty: "Դեռ ոչինչ չկա", sourcesHint: "Որտեղից են վերցված տվյալները յուրաքանչյուր պատասխանում։", asOf: "գները՝", deleteAll: "Ջնջել բոլոր զրույցները", deleteConfirm: "Ջնջե՞լ բոլոր զրույցները այս սարքից։",
  copy: "Պատճենել", copied: "Պատճենվեց", listen: "Լսել", stopListening: "Կանգնեցնել", voiceError: "Ձայնը հասանելի չէ", serverDown: "Corro սերվերին այս պահին միանալ չի հաջողվում։ Փորձեք մի փոքր ուշ։", retry: "Կրկնել", theme: "Թեմա", language: "Լեզու",
  suggestions: [
    { title: "Որտեղ է մթերքն էժան", prompt: "Կաթ 2 լ, հաց, արևածաղկի ձեթ 1 լ, կարագ 200 գ, հավ 1,5 կգ և բրինձ 1 կգ՝ որտե՞ղ է ամենաէժանը։ Ես Արաբկիրում եմ։", icon: "basket" },
    { title: "Փոխել $200 դրամի", prompt: "Որտե՞ղ է լավագույնը $200-ը դրամի փոխելու համար։ Ես Արաբկիրում եմ, տաքսիով կգնամ։", icon: "exchange" },
    { title: "Ո՞ր ձվերն առնել", prompt: "Ձու եմ ուզում առնել։ Որն առնեմ։", icon: "egg" },
    { title: "Ստուգել ընկերություն", prompt: "Ստուգիր այս ընկերությունը՝ նախքան վճարելս՝ UCOM", icon: "building" },
    { title: "Լավագույն սուրճը իր գնով", prompt: "Ո՞ր աղացած սուրճն է հիմա ամենաշահավետը։", icon: "coffee" },
    { title: "Վաճառել 300 եվրո", prompt: "Որտե՞ղ կարող եմ այսօր 300 եվրոն ամենաշահավետ փոխել դրամի։ Ես Կենտրոնում եմ։", icon: "euro" },
    { title: "Լավ և էժան ձեթ", prompt: "Արևածաղկի ո՞ր ձեթն է լավը և էժանը։", icon: "oil" },
    { title: "Մոտակա սուպերմարկետներ", prompt: "Ո՞ր սուպերմարկետներն են ամենամոտ Կոմիտասի պողոտային։", icon: "store" },
  ],
  m: {
    speed: "Արագություն", standard: "Ստանդարտ", standardHint: "Խիստ քվանտացված, 20-60 վրկ", ultrafast: "Գերարագ", ultrafastHint: "Բնօրինակ մոդել, 5-15 վրկ", unavailable: "Այս սերվերում կարգավորված չէ", speedInfo: "Արագության ռեժիմների մասին", speedSub: "Նույն մոդելը, երկու տարբերակ։", speedRowSpeed: "Արագություն", speedRowAccuracy: "Ճշգրտություն", speedRowVersion: "Տարբերակ", speedRowHost: "Աշխատում է", speedTimeStandard: "20-60 վ", speedTimeUltra: "5-15 վ", speedAccStandard: "Ավելի ցածր", speedAccUltra: "Լավագույն", speedVerStandard: "Խիստ սեղմված", speedVerUltra: "Բնօրինակ", speedFoot: "Ստանդարտ ռեժիմը խիստ քվանտացված է՝ մոդելը ուժեղ սեղմված է ավելի էժան աշխատելու համար, ուստի բարդ հարցերում կարող է նկատելիորեն պակաս ճշգրիտ լինել։",
    thinking: "Մտածողություն", off: "Անջ.", low: "Ցածր", high: "Բարձր", max: "Առավելագույն", offHint: "Ամենաարագը, հարմար է հարցերի մեծ մասի համար", usage: "ծախս", maxWarn: "Հազվադեպ է պետք։ Դանդաղ է և թանկ։",
    research: "Հետազոտություն", researchHint: "Ստուգում է ավելի շատ ապրանքանիշ և խանութ, պատասխանն ավելի երկար է",
    settings: "Կարգավորումներ", general: "Ընդհանուր", model: "Մոդել", data: "Գաղտնիություն", about: "Corro-ի մասին", defaultsHint: "Կիրառվում է յուրաքանչյուր նոր հաղորդագրության համար։ Կարող եք փոխել նաև մուտքագրման դաշտում։", languageHint: "Հավելվածի լեզուն։ Corro-ն պատասխանում է ձեր գրած լեզվով։",
    dataHint: "Զրույցները պահվում են միայն այս դիտարկիչում։ Սերվերում ոչինչ չի պահվում։", deleteAllHint: "Ջնջում է բոլոր զրույցները այս սարքից։ Հնարավոր չէ հետ բերել։", aboutText: "Corro-ն համեմատում է Parma, SAS Market և Yerevan City խանութների գները, rate.am-ի և Կենտրոնական բանկի փոխարժեքները, ինչպես նաև Պետական ռեգիստրի տվյալները։ Յուրաքանչյուր թիվ վերցվում է այս աղբյուրներից, ոչ թե ԱԲ-ի հիշողությունից։", close: "Փակել",
    searchChats: "Որոնել զրույցներում", recents: "Վերջինները", actions: "Գործողություններ", del: "Ջնջել", more: "Ավելին", open: "Բացել", navigate: "Ընտրել",
    today: "Այսօր", yesterday: "Երեկ", week: "Վերջին 7 օրը", month: "Վերջին 30 օրը", older: "Ավելի վաղ", collapse: "Փակել վահանակը", expand: "Բացել վահանակը",
    noConv: "Զրույցներ չեն գտնվել", workedFor: "Աշխատեց", workingFor: "Աշխատում է", step: "քայլ", steps: "քայլ", disclaimer: "Corro-ն կարող է սխալվել։ Ստուգեք կարևորը։",
    localOnly: "Միայն սարքում", suggestTitle: "Հարցումների հուշումներ", suggestHint: "Corro-ի պատասխանից հետո մուտքագրման դաշտում ցույց է տալիս հաջորդ հարցի հուշում։ Tab՝ օգտագործելու համար։ Այն գրելու համար վերջին հաղորդագրությունները ուղարկվում են մոդելի սերվերին։", mascot: "Թալիսման", mascotHint: "Փոքրիկ Corro-ն մուտքագրման դաշտի վրա։ Կարող եք վերցնել և բաց թողնել։", searchSettings: "Որոնել", noSettings: "Ոչինչ չգտնվեց", speedHint: "Որ սերվերն է պատասխանում։ Գերարագը նույն մոդելն է, ավելի արագ։", thinkingHint: "Որքան է Corro-ն մտածում պատասխանելուց առաջ։",
    ctxTimeTitle: "Ամսաթիվ, ժամ և լեզու", ctxTimeHint: "Յուրաքանչյուր հաղորդագրության հետ ուղարկում է ձեր ժամային գոտին և հավելվածի լեզուն, որպեսզի Corro-ն իմանա՝ առավոտ է, թե ուշ գիշեր, և ինչն է բաց։ Ոչինչ չի պահվում։", ctxLocTitle: "Մոտավոր գտնվելու վայր", ctxLocHint: "Ուղարկում է ձեր դիրքը՝ մոտ 100 մ ճշտությամբ, որպեսզի Corro-ն գտնի մոտակա խանութները, փոխանակման կետերը և տաքսիները՝ առանց հարցնելու։ Բրաուզերը նախ թույլտվություն է խնդրում։ Պատասխանելու համար փոխանցվում է AI մոդելին և քարտեզային ծառայություններին (OpenStreetMap), Corro-ն այն չի պահում։", ctxLocBlocked: "Բրաուզերն արգելափակել է տեղորոշումը այս կայքի համար։ Թույլատրեք հասցեագոտում (կողպեքի պատկերակ) կամ անջատեք այս տարբերակը։", ctxSentTitle: "Կուղարկվի հաջորդ հաղորդագրության հետ", ctxNone: "Ոչինչ։ Corro-ն չի իմանա ո՛չ ժամը, ո՛չ որտեղ եք։", ctxNoPos: "տեղորոշում՝ սպասում ենք բրաուզերին",
    historyTitle: "Զրույցների պատմություն", pricesTitle: "Գների թարմացում", pricesHint: "Խանութների գները թարմացվում են ավտոմատ՝ 3 օրը մեկ։", sourcesTitle: "Տվյալների աղբյուրներ", yourSetup: "Ձեր կարգավորումները", answers: "Պատասխաններ", privacy: "Գաղտնիություն",
  },
  steps: {
    compare_basket: "Հաշվում եմ զամբյուղը 3 խանութում", find_product: "Որոնում եմ բոլոր ապրանքներում", product_details: "Կարդում եմ պիտակը", food_facts: "Ստուգում եմ Open Food Facts-ը", best_exchange_rate: "Համեմատում եմ փոխարժեքները",
    nearest_stores: "Փնտրում եմ մոտակա խանութները", company_lookup: "Ստուգում եմ Պետական ռեգիստրում", browse_category: "Համեմատում եմ ապրանքանիշերը և ստուգում համացանցում", brand_reputation: "Ստուգում եմ ապրանքանիշը համացանցում",
    web_search: "Որոնում եմ համացանցում", web_extract: "Կարդում եմ էջերը", web_crawl: "Կարդում եմ կայքը", web_map: "Ուսումնասիրում եմ կայքի կառուցվածքը", web_research: "Հետազոտում եմ համացանցում",
    aqi__get_nearest_sensor: "Փնտրում եմ ամենամոտ օդի սենսորը", aqi__get_device_current: "Կարդում եմ օդի սենսորը", aqi__get_all_devices: "Կարդում եմ օդի բոլոր սենսորները", aqi__get_devices_by_aqi: "Զտում եմ օդի սենսորները", aqi__get_device_history: "Կարդում եմ օդի որակի պատմությունը", aqi__get_city_average: "Հաշվում եմ օդի որակի միջինը", aqi__get_worst_locations: "Փնտրում եմ ամենաաղտոտված վայրերը", aqi__get_historical_trend: "Կարդում եմ օդի որակի միտումը",
    ycity__request_login_code: "Ուղարկում եմ yerevan-city.am մուտքի կոդը", ycity__confirm_login_code: "Մտնում եմ yerevan-city.am", ycity__search_products: "Փնտրում եմ yerevan-city.am-ում", ycity__list_addresses: "Կարդում եմ առաքման հասցեները", ycity__add_to_cart: "Ավելացնում եմ զամբյուղ", ycity__remove_from_cart: "Հեռացնում եմ զամբյուղից", ycity__get_cart: "Կարդում եմ զամբյուղը",
    taxi_price: "Գնահատում եմ տաքսիի գինը", show_widget: "Պատրաստում եմ վիջեթ",
  },
  card: {
    cheapestStore: "Ամենաէժան խանութը", split: "Ամենաէժան բաժանումը", saving: "Խնայում եք", noSaving: "Մեկ խանութն արդեն ամենաէժանն է", trip: "Ճանապարհ", assumptions: "Ենթադրություններ", buy: "Ինչ որտեղ առնել", items: "ապրանք",
    missing: "Չկա", notFound: "Չի գտնվել", brands: "Ապրանքանիշեր", reputation: "Համբավ համացանցում", notChecked: "Չի ստուգվել", noInfo: "Հստակ տվյալ չկա", stores: "Խանութներ", products: "ապրանք",
    from: "սկսած", bestRate: "Լավագույն փոխարժեք", net: "Կստանաք", open: "Բաց է", closed: "Փակ է", hoursUnknown: "Ժամերն անհայտ են", vsCentral: "ԿԲ փոխարժեքից", trip2: "ճանապարհ",
    registerFacts: "Պետական ռեգիստրի տվյալներ", status: "Կարգավիճակ", registered: "Գրանցված է", taxId: "ՀՎՀՀ", disclaimer: "Ռեգիստրը ցույց է տալիս միայն իրավական փաստեր։ Այն չի կարող ասել՝ բիզնեսը ազնիվ է, թե ոչ։", nearest: "Մոտակա մասնաճյուղեր", away: "հեռավորություն", label: "Պիտակ", matches: "համընկնում ռեգիստրում", sendTaxId: "Ուղարկեք հաշիվ-ապրանքագրի կամ պայմանագրի ՀՎՀՀ-ն՝ ճշգրիտ ընկերությունը տեսնելու համար։",
    basket: "Զամբյուղ", product: "Ապրանք", cheapestPerStore: "Ամենաէժանը յուրաքանչյուր խանութում", sameProduct: "Նույն ապրանքը մի քանի խանութում", details: "Պիտակի տվյալներ", labelNone: "Խանութը պիտակի տվյալ չի ցույց տալիս", webNote: "Համացանցի ամփոփումներ, ոչ թե լաբորատոր թեստեր։ Տվյալի բացակայությունը վատ նշան չէ։", show: "Ցույց տալ", hide: "Թաքցնել", webUnavailable: "Համացանցը հասանելի չէ", webNone: "Օգտակար բան չի գտնվել", webPages: "էջ", webCaveat: "Տեքստը բաց համացանցից է։ Կարող է սխալ կամ հնացած լինել։", cached: "պահված պատճեն", taxiRide: "Տաքսի", taxiClass: { start: "Start", business: "Comfort", comfortplus: "Comfort+", standart: "Electro", vip: "Business", ultimate: "Premier", minivan: "Minivan" }, taxiPrev: "Նախորդ դասերը", taxiNext: "Ավելի շատ դասեր", taxiNoTrafficShort: "Խցանումների տվյալ չկա", taxiFromLabel: "Որտեղից", taxiToLabel: "Ու՞ր", taxiOutside: "քաղաքից դուրս", taxiEstimate: "Սպասվող գին", taxiLikely: "ամենայն հավանականությամբ", taxiBasisPrior: "բաց տվյալներով, դեռ չկալիբրավորված", taxiBasisN: "հիմնված", taxiRealPrices: "իրական գների վրա",
    taxiTraffic: "Խցանումներ հիմա", taxiUsual: "սովորականի պես", taxiVsUsual: "սովորականից", taxiLight: "սովորականից թեթև", taxiModerate: "սովորականից ծանր", taxiHeavy: "սովորականից շատ ծանր", taxiNoTraffic: "Խցանումների տվյալ չկա՝ ժամանակը հաշվարկված է դատարկ ճանապարհներով",
    taxiLive: "Yandex-ի ընթացիկ գինը", taxiCarIn: "մեքենան՝", taxiHow: "Ինչպես է հաշվվում", taxiInfoBase: "Հրապարակված սակագները այս երթուղու համար՝", taxiInfoMin: "նվազագույն", taxiInfoMultiplier: "Yandex-ը նվազագույն գնին ավելացնում է պահանջարկի հավելավճար, իսկ ուղևորությանը՝ փոքր գործակից։ Հավելվածից դուրս դրանք չեն երևում, ուստի սովորում ենք այստեղ հաղորդված իրական գներից։ Ծանրաբեռնված ժամերին կարող է ավելի թանկ լինել։", taxiShortNote: "Շատ կարճ ուղևորությունների դեպքում Yandex-ի երթուղին և վերցնելու կետը մեծապես փոխում են գինը։", taxiTariffs: "Սակագները taxi.yandex.com-ից են, գործում են մինչև",
    taxiReport: "Տեսե՞լ եք իրական գինը Yandex Go-ում։ Հայտնեք մեզ։", taxiPricePh: "գինը ֏-ով", taxiSend: "Ուղարկել", taxiThanks: "Շնորհակալություն։ Գնահատականները ավելի ճշգրիտ են դառնում յուրաքանչյուր իրական գնով։", taxiReportFail: "Չհաջողվեց ուղարկել։ Ստուգեք գինը և կրկնեք։", taxiReportPrivacy: "Պահվում են միայն հեռավորությունը, րոպեները և գինը, երբեք՝ հասցեները։", taxiLiveNote: "Գինը և մեքենայի ժամանումը՝ Yandex-ի պաշտոնական գնային API-ից։ Կարող է տարբերվել պահանջարկից և մեքենաների առկայությունից։",
    taxiFrom: "սկսած", taxiBusy: "Բազային սակագին։ Մեծ պահանջարկի ժամանակ իրական գինը կարող է մի քանի անգամ բարձր լինել։", taxiOpen: "Բացել Yandex Go-ում", taxiNote: "Բազային սակագին՝ Yandex Go-ի հրապարակած գներով։ Իրական գինը ցույց կտա միայն հավելվածը։", km: "կմ", min: "ր", straightLine: "գնահատական ուղիղ գծով", shoppingList: "Գնումների ցանկ", listTotal: "Ընդամենը", toolInput: "Մուտք", toolOutput: "Արդյունք",
    cheapest: "Ամենաէժանը", bestLabel: "Լավագույնը", lowest: "Նվազագույնը", statusActive: "Գործում է", statusInactive: "Չի գործում", statusOther: "Կարգավիճակն անհայտ է", done: "պատրաստ", youPay: "Դուք կվճարեք", showAll: "Ցույց տալ բոլորը", showLess: "Թաքցնել", moreInfo: "Ավելին", viaWeb: "Համացանցից", source: "Աղբյուր", address: "Հասցե", regActive: "Գրանցված է, լուծարում չի արձանագրվել", worthKnowing: "Արժե իմանալ", yearsShort: "տ.", comparedPer: "Համեմատություն՝", cheapestPer: "Ամենաէժանը՝", showResults: "Ցույց տալ արդյունքները", per: "մեկ",
  },
  food: { nutriscore: "Nutri-Score", noScore: "Nutri-Score դեռ չկա", nova: ["Չմշակված", "Խոհարարական բաղադրիչ", "Մշակված", "Գերմշակված"], per100: "100 գ-ում", fat: "Ճարպեր", saturatedFat: "Հագեցած ճարպեր", sugars: "Շաքարներ", salt: "Աղ", level: { low: "Քիչ", moderate: "Չափավոր", high: "Շատ" }, energy: "Էներգիա", protein: "Սպիտակուցներ", carbs: "Ածխաջրեր", fiber: "Թաղանթանյութ", contains: "Պարունակում է", additives: "Հավելումներ", labels: "Նշումներ", ingredients: "Բաղադրություն", source: "Open Food Facts համայնքի տվյալներ։ Բաղադրատոմսերը տարբերվում են ըստ երկրի, ստուգեք փաթեթը։", view: "Բացել Open Food Facts-ում" },
  s: {
    attach: "Կցել լուսանկար", attachHint: "Կտրոն, գնումների ցանկ կամ հաշիվ", attachMax: "Մինչև 3 լուսանկար", attachFail: "Չհաջողվեց կարդալ լուսանկարը։ Փորձեք JPG կամ PNG։", removePhoto: "Հեռացնել լուսանկարը", photoPrompt: "Ահա լուսանկար։ Օգնիր դրանով խնայել։", dropHere: "Քաշեք լուսանկարները այստեղ",
    answerPh: "Գրեք ձեր պատասխանը…", orType: "Ընտրեք պատասխան կամ գրեք ձերը ներքևում։", typeBelow: "Գրեք ձեր պատասխանը ներքևում։",
  },
};

export const DICTS: Record<Lang, Dict> = { en, ru, hy };
export type T = Dict;
