//! Names of columns as a reader says them: «order_date» reads «fecha de
//! pedido» and «region», «región». Only common words; any other name is kept
//! as it is, because half a translation reads worse than none.

/// Whole names whose Spanish is not the sum of their words.
const PHRASES: &[(&str, &str)] = &[
    ("average price", "precio medio"),
    ("birth date", "fecha de nacimiento"),
    ("created at", "fecha de creación"),
    ("creation date", "fecha de creación"),
    ("due date", "vencimiento"),
    ("end date", "fecha de fin"),
    ("energy consumption", "consumo de energía"),
    ("energy efficiency", "eficiencia energética"),
    ("execution time", "tiempo de ejecución"),
    ("first name", "nombre"),
    ("full name", "nombre completo"),
    ("grand total", "total general"),
    ("gross profit", "beneficio bruto"),
    ("last name", "apellidos"),
    ("net sales", "ventas netas"),
    ("order status", "estado de pedido"),
    ("payment status", "estado de pago"),
    ("power consumption", "consumo eléctrico"),
    ("response time", "tiempo de respuesta"),
    ("sale date", "fecha de venta"),
    ("sales date", "fecha de venta"),
    ("sales rep", "vendedor"),
    ("ship mode", "modo de envío"),
    ("start date", "fecha de inicio"),
    ("sub category", "subcategoría"),
    ("task status", "estado de tarea"),
    ("total amount", "importe total"),
    ("total cost", "coste total"),
    ("total price", "precio total"),
    ("total revenue", "facturación total"),
    ("total sales", "ventas totales"),
    ("unit cost", "coste unitario"),
    ("unit price", "precio unitario"),
    ("units sold", "unidades vendidas"),
    ("updated at", "fecha de cambio"),
];

const WORDS: &[(&str, &str)] = &[
    ("age", "edad"),
    ("amount", "importe"),
    ("balance", "saldo"),
    ("brand", "marca"),
    ("category", "categoría"),
    ("channel", "canal"),
    ("city", "ciudad"),
    ("company", "empresa"),
    ("cost", "coste"),
    ("country", "país"),
    ("cpu", "CPU"),
    ("currency", "moneda"),
    ("customer", "cliente"),
    ("date", "fecha"),
    ("day", "día"),
    ("delivery", "entrega"),
    ("department", "departamento"),
    ("discount", "descuento"),
    ("disk", "disco"),
    ("duration", "duración"),
    ("employee", "empleado"),
    ("energy", "energía"),
    ("error", "error"),
    ("errors", "errores"),
    ("expenses", "gastos"),
    ("gender", "género"),
    ("gpu", "GPU"),
    ("income", "ingresos"),
    ("invoice", "factura"),
    ("level", "nivel"),
    ("memory", "memoria"),
    ("method", "método"),
    ("month", "mes"),
    ("name", "nombre"),
    ("network", "red"),
    ("order", "pedido"),
    ("payment", "pago"),
    ("power", "potencia"),
    ("price", "precio"),
    ("priority", "prioridad"),
    ("product", "producto"),
    ("profit", "beneficio"),
    ("quantity", "cantidad"),
    ("ram", "RAM"),
    ("rating", "valoración"),
    ("region", "región"),
    ("revenue", "facturación"),
    ("salary", "salario"),
    ("sales", "ventas"),
    ("score", "puntuación"),
    ("segment", "segmento"),
    ("seller", "vendedor"),
    ("server", "servidor"),
    ("shipping", "envío"),
    ("speed", "velocidad"),
    ("state", "estado"),
    ("status", "situación"),
    ("stock", "existencias"),
    ("store", "tienda"),
    ("supplier", "proveedor"),
    ("task", "tarea"),
    ("tax", "impuesto"),
    ("temperature", "temperatura"),
    ("time", "tiempo"),
    ("traffic", "tráfico"),
    ("type", "tipo"),
    ("units", "unidades"),
    ("usage", "uso"),
    ("user", "usuario"),
    ("voltage", "voltaje"),
    ("warehouse", "almacén"),
    ("weight", "peso"),
    ("year", "año"),
];

/// Spanish words that data files usually write without their accent.
const ACCENTS: &[(&str, &str)] = &[
    ("almacen", "almacén"),
    ("categoria", "categoría"),
    ("codigo", "código"),
    ("creacion", "creación"),
    ("descripcion", "descripción"),
    ("dia", "día"),
    ("direccion", "dirección"),
    ("envio", "envío"),
    ("genero", "género"),
    ("metodo", "método"),
    ("numero", "número"),
    ("pais", "país"),
    ("poblacion", "población"),
    ("puntuacion", "puntuación"),
    ("region", "región"),
    ("subcategoria", "subcategoría"),
    ("telefono", "teléfono"),
];

fn find(list: &[(&str, &'static str)], wanted: &str) -> Option<&'static str> {
    list.iter()
        .find(|(name, _)| *name == wanted)
        .map(|(_, spanish)| *spanish)
}

/// «OrderDate», «order_date» and «order-date» are the same three times.
pub(super) fn split(column: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut after_lowercase = false;
    for letter in column.chars() {
        let separates = letter.is_whitespace() || matches!(letter, '_' | '-');
        if separates || (after_lowercase && letter.is_uppercase()) {
            words.push(String::new());
        }
        if !separates {
            if let Some(word) = words.last_mut() {
                word.extend(letter.to_lowercase());
            }
        }
        after_lowercase = letter.is_lowercase();
    }
    words.retain(|word| !word.is_empty());
    words
}

fn translated(column: &str) -> Option<String> {
    let words = split(column);
    if let Some(phrase) = find(PHRASES, &words.join(" ")) {
        return Some(phrase.to_owned());
    }
    match words.as_slice() {
        [only] => find(WORDS, only).map(str::to_owned),
        // English puts the owner first: «payment method», «método de pago».
        [owner, head] => Some(format!("{} de {}", find(WORDS, head)?, find(WORDS, owner)?)),
        _ => None,
    }
}

/// A column as words of a title, in Spanish when it is a common name.
pub(super) fn words(column: &str) -> String {
    if let Some(spanish) = translated(column) {
        return spanish;
    }
    let text = column
        .replace('_', " ")
        .split_whitespace()
        .map(|word| find(ACCENTS, &word.to_lowercase()).unwrap_or(word))
        .collect::<Vec<_>>()
        .join(" ");
    if text.is_empty() {
        column.to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::{words, WORDS};

    #[test]
    fn two_words_never_share_a_translation() {
        // «state» and «status» in one file would give two equal titles.
        let mut spanish = WORDS.iter().map(|(_, word)| word).collect::<Vec<_>>();
        spanish.sort();
        spanish.dedup();
        assert_eq!(spanish.len(), WORDS.len());
    }

    #[test]
    fn common_names_read_in_spanish_and_the_rest_stay_as_they_are() {
        for (column, spanish) in [
            ("Sales", "ventas"),
            ("order_date", "fecha de pedido"),
            ("OrderDate", "fecha de pedido"),
            ("payment-method", "método de pago"),
            ("Unit Price", "precio unitario"),
            ("region", "región"),
            ("cpu_usage", "uso de CPU"),
            ("Network Traffic", "tráfico de red"),
            ("power_consumption", "consumo eléctrico"),
            ("task_status", "estado de tarea"),
            ("Categoria_producto", "categoría producto"),
            ("fecha_venta", "fecha venta"),
            ("IVA_total", "IVA total"),
            // Half a translation would read worse than none.
            ("sales_xyz", "sales xyz"),
            ("___", "___"),
        ] {
            assert_eq!(words(column), spanish, "{column}");
        }
    }
}
