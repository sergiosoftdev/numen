use crate::rng::Rng;

const STARTS: &[&str] = &[
    "Val", "Kor", "Ael", "Dun", "Mor", "Thal", "Ris", "Bel", "Gor", "Nys", "Ish", "Tar", "Sel",
    "Han", "Eld", "Bra", "Cael", "Dra", "Fen", "Hal", "Jor", "Lum", "Ner", "Oth", "Pyr", "Quen",
    "Rha", "Syl", "Tor", "Ul", "Ves", "Wyn", "Zan", "Ard", "Cor", "Mal",
];

const MIDS: &[&str] = &["", "", "", "ar", "en", "al", "or", "an"];

pub const KINGDOM_ENDS: &[&str] = &[
    "dor", "heim", "land", "mar", "gard", "thos", "ria", "nor", "vik", "rast",
];

pub const VILLAGE_ENDS: &[&str] = &[
    "wick", "ford", "mere", "haven", "brook", "stead", "fall", "ton", "by", "dale",
];

pub fn generate(rng: &mut Rng, ends: &[&str]) -> String {
    let s = STARTS[rng.range(STARTS.len() as u32) as usize];
    let m = MIDS[rng.range(MIDS.len() as u32) as usize];
    let e = ends[rng.range(ends.len() as u32) as usize];
    format!("{s}{m}{e}")
}

const MALE_ENDS: &[&str] = &["or", "an", "ar", "ric", "mund", "bert", "wald", "vik", "gar", "den"];
const FEMALE_ENDS: &[&str] = &["a", "ia", "wen", "ra", "eth", "ina", "ys", "ela", "una"];

/// Nombre de persona estable a partir de una semilla (no gasta el generador de la partida).
pub fn person(seed: u32, female: bool) -> String {
    let mut h = seed.wrapping_mul(2654435761).wrapping_add(0x9E3779B9);
    let mut next = |n: usize| {
        h ^= h << 13;
        h ^= h >> 17;
        h ^= h << 5;
        (h as usize) % n
    };
    let s = STARTS[next(STARTS.len())];
    let ends = if female { FEMALE_ENDS } else { MALE_ENDS };
    format!("{s}{}", ends[next(ends.len())])
}

/// Países de Europa y sus provincias históricas: las independencias de un país toman nombre de sus propias provincias.
const REGIONS: &[(&str, &[&str])] = &[
    ("España", &["Cataluña", "Aragón", "Navarra", "Galicia", "Asturias", "Andalucía", "Castilla", "León", "Valencia", "Mallorca", "Extremadura", "Vasconia", "Murcia", "Rioja", "Cantabria"]),
    ("Francia", &["Borgoña", "Bretaña", "Normandía", "Aquitania", "Provenza", "Occitania", "Alsacia", "Lorena", "Saboya", "Córcega", "Gascuña", "Auvernia", "Anjou", "Champaña", "Picardía", "Poitou", "Languedoc", "Rosellón"]),
    ("Portugal", &["Algarve", "Alentejo", "Minho", "Beira", "Tras-os-Montes", "Madeira", "Azores"]),
    ("Inglaterra", &["Cornualles", "Mercia", "Wessex", "Northumbria", "Anglia", "Sussex", "Gales"]),
    ("Escocia", &["Hébridas", "Orcadas", "Lothian", "Galloway", "Highlands"]),
    ("Irlanda", &["Úlster", "Munster", "Leinster", "Connacht"]),
    ("Italia", &["Lombardía", "Toscana", "Piamonte", "Liguria", "Venecia", "Sicilia", "Cerdeña", "Calabria", "Umbría", "Nápoles", "Apulia", "Lacio"]),
    ("Alemania", &["Baviera", "Sajonia", "Prusia", "Renania", "Westfalia", "Suabia", "Franconia", "Turingia", "Brandeburgo", "Hesse", "Palatinado", "Mecklemburgo", "Pomerania"]),
    ("Polonia", &["Silesia", "Cuyavia", "Mazovia", "Pomerelia", "Masuria", "Pequeña Polonia", "Gran Polonia"]),
    ("Suecia", &["Escania", "Gotlandia", "Norrland", "Småland", "Dalarna", "Uppland"]),
    ("Noruega", &["Trøndelag", "Finnmark", "Vestlandet", "Telemark", "Hålogaland"]),
    ("Dinamarca", &["Jutlandia", "Selandia", "Fionia", "Bornholm", "Escania Danesa"]),
    ("Finlandia", &["Karelia", "Laponia", "Åland", "Ostrobotnia", "Savonia"]),
    ("Rusia", &["Novgorod", "Moscovia", "Kuban", "Pskov", "Smolensk", "Riazán"]),
    ("Ucrania", &["Crimea", "Podolia", "Volinia", "Galitzia", "Zaporiyia", "Cárpatos"]),
    ("Hungría", &["Banato", "Transdanubia", "Alföld", "Cumania", "Zemplén"]),
    ("Austria", &["Tirol", "Estiria", "Carintia", "Salzburgo", "Vorarlberg", "Burgenland"]),
    ("Suiza", &["Tesino", "Berna", "Uri", "Ginebra", "Grisones", "Valais"]),
    ("Bélgica", &["Flandes", "Valonia", "Hainaut", "Brabante", "Limburgo", "Namur"]),
    ("Países Bajos", &["Holanda", "Frisia", "Zelanda", "Güeldres", "Groninga", "Utrecht"]),
    ("Grecia", &["Epiro", "Tesalia", "Peloponeso", "Creta", "Ática", "Egeo"]),
    ("Bulgaria", &["Tracia", "Dobruja", "Rumelia", "Macedonia Pirin", "Balcanes"]),
    ("Rumanía", &["Transilvania", "Valaquia", "Bucovina", "Oltenia", "Muntenia", "Maramureș"]),
    ("Serbia", &["Voivodina", "Kosovo", "Šumadija", "Raška", "Sirmia"]),
    ("Croacia", &["Dalmacia", "Istria", "Eslavonia", "Zagorje", "Lika"]),
    ("Bohemia", &["Moravia", "Lusacia", "Egerland", "Pilsen", "Cerdaña Checa"]),
    ("Lituania", &["Samogitia", "Aukštaitija", "Suvalkija", "Dzūkija"]),
    ("Letonia", &["Livonia", "Curlandia", "Letgalia", "Zemgale"]),
    ("Estonia", &["Saaremaa", "Võru", "Ugandi", "Harjumaa"]),
    ("Islandia", &["Norðurland", "Vestfirðir", "Austurland", "Suðurland"]),
    ("Albania", &["Ghegueria", "Toskeria", "Dukagjin", "Labëria"]),
    ("Eslovaquia", &["Zips", "Tatra", "Orava", "Kysuce"]),
    ("Eslovenia", &["Carniola", "Prekmurje", "Litoral Esloveno", "Gorizia"]),
    ("Bosnia", &["Herzegovina", "Krajina", "Posavina", "Romanija"]),
    ("Macedonia", &["Pelagonia", "Vardar", "Ohrid", "Strumica"]),
    ("Montenegro", &["Zeta", "Bocas de Kotor", "Durmitor", "Cetinje"]),
    ("Luxemburgo", &["Ardenas", "Gutland", "Oesling"]),
    ("Bielorrusia", &["Polesia", "Grodno", "Vitebsk", "Mogilev"]),
    ("Moldavia", &["Besarabia", "Transnistria", "Gagauzia", "Budjak"]),
];

const PREFIXES: &[&str] = &["Alta", "Baja", "Nueva", "Gran", "Santa"];

/// País al que pertenece un nombre de reino (el propio país o la provincia que lo lleva, con prefijo o sin él).
pub(crate) fn country_of(name: &str) -> Option<&'static str> {
    let bare = PREFIXES.iter().find_map(|p| name.strip_prefix(&format!("{p} "))).unwrap_or(name);
    REGIONS.iter().find(|(c, provs)| *c == bare || provs.contains(&bare)).map(|(c, _)| *c)
}

/// Nombre de reino europeo que no usa ningún reino vivo. Sin `parent`: un país. Con `parent` (el reino del que
/// se independiza): una provincia del mismo país, para que de España salgan Cataluña o Galicia y no Borgoña.
pub fn kingdom_name(rng: &mut Rng, used: &[&str], parent: Option<&str>) -> String {
    let country = parent.and_then(country_of);
    let pool: Vec<&str> = match (parent, country) {
        (Some(_), Some(c)) => REGIONS.iter().find(|r| r.0 == c).map(|r| r.1.to_vec()).unwrap_or_default(),
        _ => REGIONS.iter().map(|r| r.0).collect(),
    };
    let free: Vec<&str> = pool.iter().copied().filter(|n| !used.contains(n)).collect();
    if !free.is_empty() {
        return free[rng.range(free.len() as u32) as usize].to_string();
    }
    // Todo el país está ocupado: variante con prefijo de alguna de sus provincias (o de cualquier país libre).
    let bases: Vec<&str> = if pool.is_empty() { REGIONS.iter().map(|r| r.0).collect() } else { pool };
    for _ in 0..60 {
        let base = bases[rng.range(bases.len() as u32) as usize];
        let pre = PREFIXES[rng.range(PREFIXES.len() as u32) as usize];
        let n = format!("{pre} {base}");
        if !used.contains(&n.as_str()) {
            return n;
        }
    }
    generate(rng, KINGDOM_ENDS)
}

/// Ciudades y pueblos de cada país: así una aldea de España se llama Toledo y no Quenby.
const CITIES: &[(&str, &[&str])] = &[
    ("España", &["Toledo", "Sevilla", "Granada", "Córdoba", "Burgos", "Segovia", "Salamanca", "Zaragoza", "Valladolid", "Cádiz", "Málaga", "Alicante", "Girona", "Tarragona", "Lugo", "Oviedo", "Pamplona", "Bilbao", "Teruel", "Cuenca", "Ávila", "Soria", "Badajoz", "Cáceres", "Jaén", "Almería", "Huelva", "Lleida", "Vigo", "León"]),
    ("Francia", &["Lyon", "Marsella", "Burdeos", "Toulouse", "Nantes", "Estrasburgo", "Lille", "Rennes", "Dijon", "Reims", "Orleans", "Tours", "Limoges", "Nimes", "Avignon", "Rouen", "Amiens", "Metz", "Nancy", "Grenoble", "Poitiers", "Caen", "Angers", "Cahors", "Albi", "Troyes", "Chartres", "Blois"]),
    ("Portugal", &["Lisboa", "Oporto", "Coímbra", "Braga", "Évora", "Faro", "Aveiro", "Setúbal", "Viseu", "Guimarães", "Tomar", "Sintra", "Leiria", "Beja", "Portalegre", "Bragança"]),
    ("Inglaterra", &["Londres", "York", "Bath", "Oxford", "Cambridge", "Durham", "Norwich", "Exeter", "Lincoln", "Chester", "Canterbury", "Winchester", "Bristol", "Leeds", "Derby", "Ipswich", "Carlisle", "Worcester", "Salisbury", "Gloucester", "Hereford", "Lancaster"]),
    ("Escocia", &["Edimburgo", "Glasgow", "Aberdeen", "Dundee", "Inverness", "Perth", "Stirling", "Elgin", "Oban", "Ayr", "Kelso", "Dumfries"]),
    ("Irlanda", &["Dublín", "Cork", "Galway", "Limerick", "Waterford", "Kilkenny", "Sligo", "Drogheda", "Armagh", "Tralee", "Athlone", "Wexford"]),
    ("Italia", &["Roma", "Milán", "Florencia", "Venecia", "Génova", "Turín", "Bolonia", "Pisa", "Siena", "Verona", "Padua", "Parma", "Módena", "Nápoles", "Palermo", "Bari", "Trento", "Ravena", "Perugia", "Lucca", "Mantua", "Rímini", "Cremona", "Cagliari", "Catania", "Taranto"]),
    ("Alemania", &["Múnich", "Berlín", "Hamburgo", "Colonia", "Fráncfort", "Stuttgart", "Dresde", "Leipzig", "Núremberg", "Bremen", "Hannover", "Aquisgrán", "Maguncia", "Tréveris", "Ratisbona", "Augsburgo", "Erfurt", "Lübeck", "Rostock", "Kassel", "Friburgo", "Heidelberg", "Münster", "Brunswick"]),
    ("Polonia", &["Varsovia", "Cracovia", "Gdansk", "Poznan", "Wroclaw", "Lublin", "Torun", "Szczecin", "Kielce", "Opole", "Rzeszow", "Bialystok", "Gniezno", "Plock", "Kalisz"]),
    ("Suecia", &["Estocolmo", "Gotemburgo", "Malmö", "Uppsala", "Lund", "Visby", "Örebro", "Linköping", "Västerås", "Kalmar", "Karlstad", "Umeå"]),
    ("Noruega", &["Oslo", "Bergen", "Trondheim", "Stavanger", "Tromsø", "Kristiansand", "Ålesund", "Bodø", "Drammen", "Hamar", "Narvik", "Molde"]),
    ("Dinamarca", &["Copenhague", "Aarhus", "Odense", "Aalborg", "Roskilde", "Ribe", "Esbjerg", "Viborg", "Horsens", "Kolding"]),
    ("Finlandia", &["Helsinki", "Turku", "Tampere", "Oulu", "Vaasa", "Lahti", "Kuopio", "Porvoo", "Rovaniemi", "Pori", "Joensuu"]),
    ("Rusia", &["Moscú", "San Petersburgo", "Kazán", "Nizhni Nóvgorod", "Tver", "Yaroslavl", "Vladimir", "Kursk", "Rostov", "Samara", "Tula", "Vólogda", "Súzdal", "Kostromá"]),
    ("Ucrania", &["Kiev", "Leópolis", "Odesa", "Járkov", "Poltava", "Chernígov", "Lutsk", "Dnipro", "Jersón", "Vinnitsa", "Zhitómir", "Sumi"]),
    ("Hungría", &["Budapest", "Debrecen", "Szeged", "Pécs", "Győr", "Eger", "Miskolc", "Veszprém", "Székesfehérvár", "Sopron", "Esztergom"]),
    ("Austria", &["Viena", "Salzburgo", "Innsbruck", "Graz", "Linz", "Klagenfurt", "Bregenz", "Villach", "Steyr", "Krems", "Wels"]),
    ("Suiza", &["Zúrich", "Berna", "Basilea", "Lucerna", "Ginebra", "Lausana", "San Galo", "Coira", "Friburgo", "Schwyz", "Sion", "Thun"]),
    ("Bélgica", &["Bruselas", "Brujas", "Gante", "Amberes", "Lieja", "Namur", "Lovaina", "Mons", "Malinas", "Ypres", "Charleroi", "Tournai"]),
    ("Países Bajos", &["Ámsterdam", "Róterdam", "Utrecht", "Delft", "Leiden", "Haarlem", "Groninga", "Breda", "Zwolle", "Nimega", "Arnhem", "Maastricht"]),
    ("Grecia", &["Atenas", "Tebas", "Esparta", "Corinto", "Larisa", "Patras", "Delfos", "Olimpia", "Argos", "Rodas", "Heraclión", "Salónica"]),
    ("Bulgaria", &["Sofía", "Plovdiv", "Varna", "Burgas", "Ruse", "Veliko Tarnovo", "Stara Zagora", "Pleven", "Sliven", "Shumen"]),
    ("Rumanía", &["Bucarest", "Cluj", "Timisoara", "Iasi", "Brasov", "Sibiu", "Constanza", "Craiova", "Oradea", "Alba Iulia", "Targu Mures"]),
    ("Serbia", &["Belgrado", "Novi Sad", "Niš", "Kragujevac", "Subotica", "Kruševac", "Čačak", "Smederevo", "Valjevo"]),
    ("Croacia", &["Zagreb", "Split", "Dubrovnik", "Zadar", "Rijeka", "Osijek", "Pula", "Šibenik", "Varaždin", "Karlovac"]),
    ("Bohemia", &["Praga", "Brno", "Olomouc", "Pilsen", "Liberec", "Kutná Hora", "Hradec Králové", "České Budějovice", "Karlovy Vary", "Tábor"]),
    ("Lituania", &["Vilna", "Kaunas", "Klaipeda", "Siauliai", "Panevezys", "Trakai", "Alytus", "Marijampole"]),
    ("Letonia", &["Riga", "Daugavpils", "Liepaja", "Jelgava", "Cesis", "Ventspils", "Jurmala", "Valmiera"]),
    ("Estonia", &["Tallin", "Tartu", "Narva", "Pärnu", "Viljandi", "Haapsalu", "Kuressaare", "Rakvere"]),
    ("Islandia", &["Reikiavik", "Akureyri", "Selfoss", "Isafjordur", "Vik", "Husavik", "Egilsstadir", "Borgarnes"]),
    ("Albania", &["Tirana", "Durrës", "Shkodër", "Vlorë", "Berat", "Gjirokastër", "Elbasan", "Korçë", "Kruja"]),
    ("Eslovaquia", &["Bratislava", "Kosice", "Nitra", "Zilina", "Presov", "Trencin", "Banská Bystrica", "Trnava"]),
    ("Eslovenia", &["Liubliana", "Maribor", "Celje", "Kranj", "Koper", "Ptuj", "Bled", "Novo Mesto"]),
    ("Bosnia", &["Sarajevo", "Mostar", "Banja Luka", "Tuzla", "Zenica", "Jajce", "Travnik", "Bihac"]),
    ("Macedonia", &["Skopie", "Ohrid", "Bitola", "Prilep", "Tetovo", "Veles", "Kumanovo", "Stip"]),
    ("Montenegro", &["Podgorica", "Cetinje", "Kotor", "Budva", "Niksic", "Bar", "Herceg Novi", "Ulcinj"]),
    ("Luxemburgo", &["Luxemburgo", "Esch", "Echternach", "Vianden", "Diekirch", "Wiltz", "Clervaux"]),
    ("Bielorrusia", &["Minsk", "Grodno", "Brest", "Vitebsk", "Mogilev", "Gomel", "Pinsk", "Polotsk"]),
    ("Moldavia", &["Chisinau", "Balti", "Tiraspol", "Soroca", "Orhei", "Cahul", "Bender", "Ungheni"]),
];

const TOWN_SUFFIX: &[&str] = &["la Vieja", "la Nueva", "del Norte", "del Sur", "Alta", "Baja", "del Valle", "del Puerto", "del Este", "del Oeste", "del Río", "del Monte", "de la Frontera", "del Lago", "Mayor", "Menor", "del Camino", "de los Pinos"];

/// Nombre de aldea europeo según el país del reino al que pertenece, sin repetir ninguno ya en uso.
pub fn village_name(rng: &mut Rng, used: &std::collections::HashSet<String>, kingdom: &str) -> String {
    let country = country_of(kingdom).or_else(|| REGIONS.get(rng.range(REGIONS.len() as u32) as usize).map(|r| r.0));
    let pool: &[&str] = CITIES.iter().find(|c| Some(c.0) == country).map(|c| c.1).unwrap_or(&[]);
    let free: Vec<&str> = pool.iter().copied().filter(|n| !used.contains(*n)).collect();
    if !free.is_empty() {
        return free[rng.range(free.len() as u32) as usize].to_string();
    }
    // País agotado: variante con sufijo de alguna de sus ciudades.
    if !pool.is_empty() {
        for _ in 0..80 {
            let base = pool[rng.range(pool.len() as u32) as usize];
            let suf = TOWN_SUFFIX[rng.range(TOWN_SUFFIX.len() as u32) as usize];
            let n = format!("{base} {suf}");
            if !used.contains(&n) {
                return n;
            }
        }
        let n = pool[rng.range(pool.len() as u32) as usize];
        let roman = ["II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII"];
        for r in roman {
            let name = format!("{n} {r}");
            if !used.contains(&name) {
                return name;
            }
        }
        return format!("{n} {}", used.len());
    }
    generate(rng, VILLAGE_ENDS)
}

/// ¿Es un nombre inventado por el generador antiguo (sílaba inicial + final)? Los nombres puestos a mano no lo son.
pub fn looks_generated(name: &str, ends: &[&str]) -> bool {
    STARTS.iter().any(|s| name.starts_with(s)) && ends.iter().any(|e| name.ends_with(e)) && !name.contains(' ')
}

/// Estilo arquitectónico de un reino según su país: 0 mediterráneo, 1 nórdico, 2 eslavo, 3 atlántico y centroeuropeo.
pub fn style_of(name: &str) -> u8 {
    match country_of(name) {
        Some("España" | "Portugal" | "Italia" | "Grecia" | "Croacia" | "Albania" | "Montenegro" | "Macedonia" | "Bulgaria" | "Eslovenia") => 0,
        Some("Suecia" | "Noruega" | "Dinamarca" | "Finlandia" | "Islandia" | "Estonia" | "Escocia") => 1,
        Some("Rusia" | "Ucrania" | "Polonia" | "Bielorrusia" | "Serbia" | "Bosnia" | "Eslovaquia" | "Bohemia" | "Lituania" | "Letonia" | "Moldavia" | "Rumanía" | "Hungría") => 2,
        _ => 3,
    }
}
