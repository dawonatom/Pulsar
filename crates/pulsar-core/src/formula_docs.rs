//! Catálogo de funciones de fórmulas (para el editor: lista, ayuda y ejemplo al pasar el ratón).

pub struct FnDoc {
    pub name: &'static str,
    pub cat: &'static str,
    pub sig: &'static str,
    pub desc: &'static str,
    /// Ejemplo evaluable sin propiedades.
    pub example: &'static str,
}

impl FnDoc {
    /// Firma traducida al idioma activo (si no hay traducción, la del catálogo).
    pub fn sig(&self) -> &'static str {
        translated(self.name, "sig", self.sig)
    }

    /// Descripción traducida al idioma activo.
    pub fn desc(&self) -> &'static str {
        translated(self.name, "desc", self.desc)
    }
}

fn translated(name: &str, field: &str, fallback: &'static str) -> &'static str {
    let key = format!("fn.{name}.{field}");
    let t = crate::i18n::tr(&key);
    if t == key { fallback } else { t }
}

/// Nombre de una categoría en el idioma activo.
pub fn category_label(cat: &'static str) -> &'static str {
    let key = format!("fn.cat.{cat}");
    let t = crate::i18n::tr(&key);
    if t == key { cat } else { t }
}

const fn d(
    cat: &'static str,
    name: &'static str,
    sig: &'static str,
    desc: &'static str,
    example: &'static str,
) -> FnDoc {
    FnDoc {
        name,
        cat,
        sig,
        desc,
        example,
    }
}

pub const CATEGORIES: [&str; 7] = [
    "Avisos", "Lógica", "Texto", "Número", "Fecha", "Lista", "Otras",
];

pub const FUNCTIONS: &[FnDoc] = &[
    d(
        "Avisos",
        "notify",
        "notify(condición, mensaje, [fecha], [color_etiqueta], [color_detalle], [detalle])",
        "Lanza una notificación en la campana cuando la condición se cumple. El mensaje sale como una etiqueta del color que indiques (un nombre como red, blue, green, orange… o #rrggbb). La fecha, el color del detalle y el texto del detalle son opcionales; sin detalle se muestra la fecha. Para que NO avise en ciertos casos, añade a la condición lo contrario, por ejemplo: and prop(\"Estado\") != \"Listo\".",
        "notify(dateBetween(\"2026-05-01\", today(), \"days\") <= 2 and prop(\"Estado\") != \"Listo\", \"Entrega próxima\", \"2026-05-01\", \"#411DC2\", \"gray\", \"Entrega de la semana\")",
    ),
    d(
        "Lógica",
        "if",
        "if(condición, si_cierto, si_falso)",
        "Devuelve un valor u otro según la condición.",
        "if(2 > 1, \"sí\", \"no\")",
    ),
    d(
        "Lógica",
        "ifs",
        "ifs(cond1, valor1, cond2, valor2, …, por_defecto)",
        "Como varios if encadenados; el último valor es el de respaldo.",
        "ifs(false, 1, false, 2, 3)",
    ),
    d(
        "Lógica",
        "let",
        "let(nombre, valor, expresión)",
        "Guarda un valor en una variable para usarlo en la expresión.",
        "let(radio, 4, round(pi() * radio ^ 2))",
    ),
    d(
        "Lógica",
        "lets",
        "lets(n1, v1, n2, v2, …, expresión)",
        "Varias variables a la vez.",
        "lets(a, \"Hola\", b, \"mundo\", a + \" \" + b)",
    ),
    d(
        "Lógica",
        "empty",
        "empty(valor)",
        "¿Está vacío? Cuentan como vacíos 0, \"\" y [].",
        "empty(\"\")",
    ),
    d(
        "Lógica",
        "not",
        "not(valor)",
        "Invierte un booleano (también `!valor`).",
        "not(false)",
    ),
    d(
        "Lógica",
        "and",
        "and(a, b, …)",
        "Cierto si todos lo son (también `a and b` o `a && b`).",
        "and(true, 1 > 0)",
    ),
    d(
        "Lógica",
        "or",
        "or(a, b, …)",
        "Cierto si alguno lo es (también `a or b` o `a || b`).",
        "or(false, 1 > 0)",
    ),
    d(
        "Lógica",
        "equal",
        "equal(a, b)",
        "Igualdad, como `a == b`.",
        "equal(1, 1)",
    ),
    d(
        "Lógica",
        "unequal",
        "unequal(a, b)",
        "Desigualdad, como `a != b`.",
        "unequal(1, 2)",
    ),
    d(
        "Texto",
        "length",
        "length(texto o lista)",
        "Número de caracteres o de elementos.",
        "length(\"Notion\")",
    ),
    d(
        "Texto",
        "substring",
        "substring(texto, inicio, [fin])",
        "Parte del texto; el inicio cuenta, el fin no.",
        "substring(\"Notion\", 3)",
    ),
    d(
        "Texto",
        "contains",
        "contains(texto, buscar)",
        "¿Contiene el texto buscado?",
        "contains(\"Notion\", \"ti\")",
    ),
    d(
        "Texto",
        "test",
        "test(texto, regex)",
        "¿Coincide con la expresión regular?",
        "test(\"abc123\", \"\\\\d+\")",
    ),
    d(
        "Texto",
        "match",
        "match(texto, regex)",
        "Lista con todas las coincidencias.",
        "match(\"a1b22\", \"\\\\d+\")",
    ),
    d(
        "Texto",
        "replace",
        "replace(texto, regex, nuevo)",
        "Reemplaza la primera coincidencia.",
        "replace(\"a-b-c\", \"-\", \"+\")",
    ),
    d(
        "Texto",
        "replaceAll",
        "replaceAll(texto, regex, nuevo)",
        "Reemplaza todas las coincidencias.",
        "replaceAll(\"a-b-c\", \"-\", \"+\")",
    ),
    d(
        "Texto",
        "lower",
        "lower(texto)",
        "Pasa a minúsculas.",
        "lower(\"HOLA\")",
    ),
    d(
        "Texto",
        "upper",
        "upper(texto)",
        "Pasa a mayúsculas.",
        "upper(\"hola\")",
    ),
    d(
        "Texto",
        "repeat",
        "repeat(texto, veces)",
        "Repite el texto.",
        "repeat(\"0\", 4)",
    ),
    d(
        "Texto",
        "trim",
        "trim(texto)",
        "Quita los espacios de los extremos.",
        "trim(\"  hola  \")",
    ),
    d(
        "Texto",
        "padStart",
        "padStart(texto, largo, relleno)",
        "Rellena por la izquierda hasta el largo indicado.",
        "padStart(\"7\", 3, \"0\")",
    ),
    d(
        "Texto",
        "padEnd",
        "padEnd(texto, largo, relleno)",
        "Rellena por la derecha hasta el largo indicado.",
        "padEnd(\"7\", 3, \"0\")",
    ),
    d(
        "Texto",
        "startsWith",
        "startsWith(texto, inicio)",
        "¿Empieza con ese texto?",
        "startsWith(\"Notion\", \"No\")",
    ),
    d(
        "Texto",
        "endsWith",
        "endsWith(texto, final)",
        "¿Termina con ese texto?",
        "endsWith(\"Notion\", \"on\")",
    ),
    d(
        "Texto",
        "split",
        "split(texto, separador)",
        "Divide el texto en una lista.",
        "split(\"a,b,c\", \",\")",
    ),
    d(
        "Texto",
        "join",
        "join(lista, separador)",
        "Une una lista en un texto.",
        "join([\"a\", \"b\"], \"-\")",
    ),
    d(
        "Texto",
        "format",
        "format(valor)",
        "Convierte cualquier valor en texto.",
        "format(1234)",
    ),
    d(
        "Texto",
        "concat",
        "concat(a, b, …)",
        "Une textos (o listas).",
        "concat(\"Hola\", \" \", \"mundo\")",
    ),
    d(
        "Texto",
        "link",
        "link(etiqueta, url)",
        "Crea un enlace.",
        "link(\"Pulsar\", \"https://example.com\")",
    ),
    d(
        "Texto",
        "style",
        "style(texto, estilo, …)",
        "Da formato: \"b\" negrita, \"i\" cursiva, \"u\" subrayado, \"s\" tachado, \"c\" código, colores (\"red\", \"blue\"…, o \"red_background\").",
        "style(\"Urgente\", \"b\", \"red\")",
    ),
    d(
        "Texto",
        "unstyle",
        "unstyle(texto, [estilo, …])",
        "Quita el formato (todo, o solo los estilos indicados).",
        "unstyle(style(\"Hola\", \"b\"))",
    ),
    d(
        "Número",
        "add",
        "add(a, b)",
        "Suma, como `a + b`.",
        "add(1, 2)",
    ),
    d(
        "Número",
        "subtract",
        "subtract(a, b)",
        "Resta, como `a - b`.",
        "subtract(5, 2)",
    ),
    d(
        "Número",
        "multiply",
        "multiply(a, b)",
        "Multiplica, como `a * b`.",
        "multiply(3, 4)",
    ),
    d(
        "Número",
        "divide",
        "divide(a, b)",
        "Divide, como `a / b`.",
        "divide(5, 10)",
    ),
    d(
        "Número",
        "mod",
        "mod(a, b)",
        "Resto, como `a % b`.",
        "mod(7, 3)",
    ),
    d(
        "Número",
        "pow",
        "pow(base, exponente)",
        "Potencia, como `a ^ b`.",
        "pow(2, 10)",
    ),
    d("Número", "abs", "abs(número)", "Valor absoluto.", "abs(-4)"),
    d(
        "Número",
        "ceil",
        "ceil(número)",
        "Redondea hacia arriba.",
        "ceil(1.2)",
    ),
    d(
        "Número",
        "floor",
        "floor(número)",
        "Redondea hacia abajo.",
        "floor(1.8)",
    ),
    d(
        "Número",
        "round",
        "round(número, [decimales])",
        "Redondea; con decimales negativos redondea a decenas, centenas…",
        "round(1.234, 2)",
    ),
    d(
        "Número",
        "sqrt",
        "sqrt(número)",
        "Raíz cuadrada.",
        "sqrt(16)",
    ),
    d("Número", "cbrt", "cbrt(número)", "Raíz cúbica.", "cbrt(27)"),
    d(
        "Número",
        "exp",
        "exp(número)",
        "e elevado al número.",
        "exp(1)",
    ),
    d(
        "Número",
        "ln",
        "ln(número)",
        "Logaritmo natural.",
        "ln(e())",
    ),
    d(
        "Número",
        "log10",
        "log10(número)",
        "Logaritmo en base 10.",
        "log10(1000)",
    ),
    d(
        "Número",
        "log2",
        "log2(número)",
        "Logaritmo en base 2.",
        "log2(8)",
    ),
    d(
        "Número",
        "sign",
        "sign(número)",
        "1, -1 o 0 según el signo.",
        "sign(-9)",
    ),
    d("Número", "pi", "pi()", "La constante π.", "pi()"),
    d("Número", "e", "e()", "La constante e.", "e()"),
    d(
        "Número",
        "min",
        "min(a, b, …)",
        "El menor (acepta listas).",
        "min(3, 1, 2)",
    ),
    d(
        "Número",
        "max",
        "max(a, b, …)",
        "El mayor (acepta listas).",
        "max([3, 1], 2)",
    ),
    d(
        "Número",
        "sum",
        "sum(a, b, …)",
        "Suma de todos (acepta listas).",
        "sum([1, 2, 3], 4, 5)",
    ),
    d(
        "Número",
        "mean",
        "mean(a, b, …)",
        "Media (acepta listas).",
        "mean(1, 2, 3)",
    ),
    d(
        "Número",
        "median",
        "median(a, b, …)",
        "Mediana (acepta listas).",
        "median([1, 2, 3], 4)",
    ),
    d(
        "Número",
        "toNumber",
        "toNumber(valor)",
        "Convierte texto, booleano o fecha en número.",
        "toNumber(\"2\")",
    ),
    d(
        "Número",
        "formatNumber",
        "formatNumber(número, [formato], [decimales])",
        "Formato \"usd\", \"eur\", \"gbp\", \"percent\"… con separador de miles.",
        "formatNumber(1234.5, \"usd\")",
    ),
    d(
        "Fecha",
        "now",
        "now()",
        "Fecha y hora actuales.",
        "now() > parseDate(\"2020-01-01\")",
    ),
    d(
        "Fecha",
        "today",
        "today()",
        "El día de hoy (sin hora).",
        "today() >= parseDate(\"2020-01-01\")",
    ),
    d(
        "Fecha",
        "parseDate",
        "parseDate(texto)",
        "Convierte un texto ISO 8601 en fecha.",
        "parseDate(\"2022-01-01\")",
    ),
    d(
        "Fecha",
        "timestamp",
        "timestamp(fecha)",
        "Milisegundos desde 1970.",
        "timestamp(parseDate(\"2022-01-01\")) > 0",
    ),
    d(
        "Fecha",
        "fromTimestamp",
        "fromTimestamp(ms)",
        "Fecha a partir de milisegundos.",
        "fromTimestamp(1640995200000)",
    ),
    d(
        "Fecha",
        "year",
        "year(fecha)",
        "El año.",
        "year(\"2026-03-05\")",
    ),
    d(
        "Fecha",
        "month",
        "month(fecha)",
        "El mes (1 a 12).",
        "month(\"2026-03-05\")",
    ),
    d(
        "Fecha",
        "date",
        "date(fecha)",
        "El día del mes (1 a 31).",
        "date(\"2026-03-05\")",
    ),
    d(
        "Fecha",
        "day",
        "day(fecha)",
        "El día de la semana (1 lunes … 7 domingo).",
        "day(\"2026-03-05\")",
    ),
    d(
        "Fecha",
        "week",
        "week(fecha)",
        "La semana del año (1 a 53).",
        "week(\"2026-03-05\")",
    ),
    d(
        "Fecha",
        "hour",
        "hour(fecha)",
        "La hora (0 a 23).",
        "hour(\"2026-03-05 17:09\")",
    ),
    d(
        "Fecha",
        "minute",
        "minute(fecha)",
        "Los minutos (0 a 59).",
        "minute(\"2026-03-05 17:09\")",
    ),
    d(
        "Fecha",
        "dateAdd",
        "dateAdd(fecha, cantidad, unidad)",
        "Suma tiempo. Unidades: years, quarters, months, weeks, days, hours, minutes.",
        "dateAdd(\"2026-01-31\", 1, \"months\")",
    ),
    d(
        "Fecha",
        "dateSubtract",
        "dateSubtract(fecha, cantidad, unidad)",
        "Resta tiempo.",
        "dateSubtract(\"2026-03-05\", 2, \"days\")",
    ),
    d(
        "Fecha",
        "dateBetween",
        "dateBetween(fecha1, fecha2, unidad)",
        "Diferencia fecha1 − fecha2 en unidades completas (negativa si fecha1 es anterior).",
        "dateBetween(\"2026-03-10\", \"2026-03-01\", \"days\")",
    ),
    d(
        "Fecha",
        "dateRange",
        "dateRange(inicio, fin)",
        "Crea un rango de fechas.",
        "dateRange(\"2026-01-01\", \"2026-01-09\")",
    ),
    d(
        "Fecha",
        "dateStart",
        "dateStart(rango)",
        "Inicio de un rango.",
        "dateStart(dateRange(\"2026-01-01\", \"2026-01-09\"))",
    ),
    d(
        "Fecha",
        "dateEnd",
        "dateEnd(rango)",
        "Fin de un rango.",
        "dateEnd(dateRange(\"2026-01-01\", \"2026-01-09\"))",
    ),
    d(
        "Fecha",
        "formatDate",
        "formatDate(fecha, formato)",
        "Formato con YYYY, MM, DD, HH, mm, MMMM, dddd, h, A… Entre [corchetes] va texto literal.",
        "formatDate(\"2026-03-05\", \"D [de] MMMM, Y\")",
    ),
    d(
        "Lista",
        "at",
        "at(lista, índice)",
        "Elemento en esa posición (desde 0; negativo cuenta desde el final).",
        "at([4, 5, 6], 1)",
    ),
    d(
        "Lista",
        "first",
        "first(lista)",
        "Primer elemento.",
        "first([4, 5, 6])",
    ),
    d(
        "Lista",
        "last",
        "last(lista)",
        "Último elemento.",
        "last([4, 5, 6])",
    ),
    d(
        "Lista",
        "slice",
        "slice(lista, inicio, [fin])",
        "Parte de la lista.",
        "slice([1, 2, 3, 4], 1, 3)",
    ),
    d(
        "Lista",
        "sort",
        "sort(lista)",
        "Ordena de menor a mayor.",
        "sort([3, 1, 2])",
    ),
    d(
        "Lista",
        "reverse",
        "reverse(lista)",
        "Invierte el orden.",
        "reverse([1, 2, 3])",
    ),
    d(
        "Lista",
        "unique",
        "unique(lista)",
        "Quita los repetidos.",
        "unique([1, 1, 2])",
    ),
    d(
        "Lista",
        "flat",
        "flat(lista)",
        "Aplana una lista de listas.",
        "flat([[1], [2, 3]])",
    ),
    d(
        "Lista",
        "includes",
        "includes(lista, valor)",
        "¿La lista contiene el valor?",
        "includes([1, 2, 3], 2)",
    ),
    d(
        "Lista",
        "find",
        "find(lista, condición)",
        "Primer elemento que cumple la condición (usa `current`).",
        "find([1, 5, 9], current > 3)",
    ),
    d(
        "Lista",
        "findIndex",
        "findIndex(lista, condición)",
        "Posición del primero que cumple, o -1.",
        "findIndex([1, 5, 9], current > 3)",
    ),
    d(
        "Lista",
        "filter",
        "filter(lista, condición)",
        "Los elementos que cumplen la condición.",
        "filter([1, 2, 3, 4], current % 2 == 0)",
    ),
    d(
        "Lista",
        "some",
        "some(lista, condición)",
        "¿Alguno cumple la condición?",
        "some([1, 2], current > 1)",
    ),
    d(
        "Lista",
        "every",
        "every(lista, condición)",
        "¿Todos cumplen la condición?",
        "every([1, 2], current > 0)",
    ),
    d(
        "Lista",
        "map",
        "map(lista, expresión)",
        "Transforma cada elemento; `current` es el elemento e `index` su posición.",
        "map([1, 2, 3], current + index)",
    ),
    d(
        "Otras",
        "prop",
        "prop(\"Propiedad\")",
        "El valor de otra propiedad de la misma fila.",
        "prop(\"Nada\")",
    ),
    d(
        "Otras",
        "name",
        "name(persona)",
        "Nombre de una persona.",
        "name(\"Ana\")",
    ),
    d(
        "Otras",
        "email",
        "email(persona)",
        "Correo de una persona.",
        "email(\"ana@example.com\")",
    ),
    d(
        "Otras",
        "id",
        "id()",
        "Identificador de la fila actual.",
        "length(id()) >= 0",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::{Value, eval};

    #[test]
    fn every_example_runs() {
        let none = |_: &str| Value::Empty;
        for f in FUNCTIONS {
            if let Err(e) = eval(f.example, &none) {
                panic!("{}: {} → {e}", f.name, f.example);
            }
            assert!(CATEGORIES.contains(&f.cat), "{}", f.cat);
        }
    }
}
