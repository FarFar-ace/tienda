use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
    Form, Router,
};
use sqlx::{mysql::MySqlPoolOptions, MySqlPool, Row};
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Email,
    Number,
    
    Select(&'static str),
    
    Choice(&'static [&'static str]),
}

struct Field {
    name: &'static str,
    label: &'static str,
    kind: Kind,
}

struct Entity {
    key: &'static str,
    title: &'static str,
    table: &'static str,
    headers: &'static [&'static str],
    
    list_sql: &'static str,
    fields: &'static [Field],
}

static ENTITIES: &[Entity] = &[
    Entity {
        key: "categorias",
        title: "Categorías",
        table: "categorias",
        headers: &["ID", "Nombre", "Descripción"],
        list_sql: "SELECT CAST(id AS CHAR), nombre, IFNULL(descripcion,'') FROM categorias ORDER BY id",
        fields: &[
            Field { name: "nombre", label: "Nombre", kind: Kind::Text },
            Field { name: "descripcion", label: "Descripción", kind: Kind::Text },
        ],
    },
    Entity {
        key: "productos",
        title: "Productos",
        table: "productos",
        headers: &["ID", "Nombre", "Precio", "Stock", "Categoría"],
        list_sql: "SELECT CAST(p.id AS CHAR), p.nombre, CAST(p.precio AS CHAR), CAST(p.stock AS CHAR), c.nombre \
                   FROM productos p JOIN categorias c ON c.id = p.categoria_id ORDER BY p.id",
        fields: &[
            Field { name: "nombre", label: "Nombre", kind: Kind::Text },
            Field { name: "precio", label: "Precio", kind: Kind::Number },
            Field { name: "stock", label: "Stock", kind: Kind::Number },
            Field {
                name: "categoria_id",
                label: "Categoría",
                kind: Kind::Select("SELECT CAST(id AS CHAR), nombre FROM categorias ORDER BY nombre"),
            },
        ],
    },
    Entity {
        key: "clientes",
        title: "Clientes",
        table: "clientes",
        headers: &["ID", "Nombre", "Email", "Teléfono"],
        list_sql: "SELECT CAST(id AS CHAR), nombre, email, IFNULL(telefono,'') FROM clientes ORDER BY id",
        fields: &[
            Field { name: "nombre", label: "Nombre", kind: Kind::Text },
            Field { name: "email", label: "Email", kind: Kind::Email },
            Field { name: "telefono", label: "Teléfono", kind: Kind::Text },
        ],
    },
    Entity {
        key: "pedidos",
        title: "Pedidos",
        table: "pedidos",
        headers: &["ID", "Cliente", "Fecha", "Estado"],
        list_sql: "SELECT CAST(p.id AS CHAR), c.nombre, CAST(p.fecha AS CHAR), CAST(p.estado AS CHAR) \
                   FROM pedidos p JOIN clientes c ON c.id = p.cliente_id ORDER BY p.id DESC",
        fields: &[
            Field {
                name: "cliente_id",
                label: "Cliente",
                kind: Kind::Select("SELECT CAST(id AS CHAR), nombre FROM clientes ORDER BY nombre"),
            },
            Field {
                name: "estado",
                label: "Estado",
                kind: Kind::Choice(&["pendiente", "pagado", "enviado", "cancelado"]),
            },
        ],
    },
    Entity {
        key: "detalle",
        title: "Detalle de pedidos",
        table: "detalle_pedido",
        headers: &["ID", "Pedido", "Producto", "Cant.", "Precio unit.", "Subtotal"],
        list_sql: "SELECT CAST(d.id AS CHAR), CONCAT('#', d.pedido_id, ' - ', c.nombre), pr.nombre, \
                   CAST(d.cantidad AS CHAR), CAST(d.precio_unitario AS CHAR), CAST(d.cantidad*d.precio_unitario AS CHAR) \
                   FROM detalle_pedido d \
                   JOIN pedidos p ON p.id = d.pedido_id \
                   JOIN clientes c ON c.id = p.cliente_id \
                   JOIN productos pr ON pr.id = d.producto_id ORDER BY d.id DESC",
        fields: &[
            Field {
                name: "pedido_id",
                label: "Pedido",
                kind: Kind::Select("SELECT CAST(id AS CHAR), CONCAT('Pedido #', id) FROM pedidos ORDER BY id DESC"),
            },
            Field {
                name: "producto_id",
                label: "Producto",
                kind: Kind::Select("SELECT CAST(id AS CHAR), nombre FROM productos ORDER BY nombre"),
            },
            Field { name: "cantidad", label: "Cantidad", kind: Kind::Number },
            Field { name: "precio_unitario", label: "Precio unitario", kind: Kind::Number },
        ],
    },
];

fn find(key: &str) -> Option<&'static Entity> {
    ENTITIES.iter().find(|e| e.key == key)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

fn page(title: &str, body: &str) -> Html<String> {
    let nav: String = ENTITIES
        .iter()
        .map(|e| format!("<a href=\"/{}\">{}</a>", e.key, e.title))
        .collect();
    Html(format!(
        r#"<!doctype html><html lang="es"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1"><title>{title} · Tienda</title>
<style>
body{{font-family:system-ui,sans-serif;margin:0;background:#f5f6f8;color:#222}}
nav{{background:#1f2937;padding:12px 24px;display:flex;gap:18px;flex-wrap:wrap}}
nav a{{color:#fff;text-decoration:none}} nav a.brand{{font-weight:700}}
main{{max-width:960px;margin:24px auto;padding:0 16px}}
table{{width:100%;border-collapse:collapse;background:#fff}}
th,td{{padding:8px 10px;border-bottom:1px solid #e5e7eb;text-align:left}} th{{background:#e5e7eb}}
.btn{{display:inline-block;padding:6px 12px;border-radius:6px;border:0;background:#2563eb;color:#fff;text-decoration:none;cursor:pointer;font-size:14px}}
.btn.red{{background:#dc2626}} .btn.gray{{background:#6b7280}}
form.inline{{display:inline}} label{{display:block;margin:12px 0 4px;font-weight:600}}
input,select{{width:100%;padding:8px;border:1px solid #cbd5e1;border-radius:6px;box-sizing:border-box}}
.card{{background:#fff;padding:20px;border-radius:8px;max-width:480px}}
.err{{background:#fee2e2;border:1px solid #fca5a5;padding:12px;border-radius:6px}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:12px}}
.grid a{{background:#fff;padding:18px;border-radius:8px;text-decoration:none;color:inherit}}
.grid b{{font-size:28px;display:block}}
</style></head><body>
<nav><a class="brand" href="/">🛒 Tienda</a>{nav}</nav><main>{body}</main></body></html>"#
    ))
}

fn error(status: StatusCode, msg: &str) -> Response {
    let body = format!(
        "<div class=\"err\"><b>Error:</b> {}</div><p><a class=\"btn gray\" href=\"javascript:history.back()\">Volver</a></p>",
        esc(msg)
    );
    (status, page("Error", &body)).into_response()
}

fn db_err(e: sqlx::Error) -> Response {
    error(StatusCode::BAD_REQUEST, &e.to_string())
}

async fn index(State(db): State<MySqlPool>) -> Response {
    let mut cards = String::new();
    for e in ENTITIES {
        let n: i64 = sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {}", e.table))
            .fetch_one(&db)
            .await
            .unwrap_or(0);
        cards += &format!("<a href=\"/{}\"><b>{}</b>{}</a>", e.key, n, e.title);
    }
    page("Inicio", &format!("<h1>Panel</h1><div class=\"grid\">{cards}</div>")).into_response()
}


async fn list(State(db): State<MySqlPool>, Path(t): Path<String>) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    let rows = match sqlx::query(e.list_sql).fetch_all(&db).await {
        Ok(r) => r,
        Err(err) => return db_err(err),
    };
    let head: String = e.headers.iter().map(|h| format!("<th>{h}</th>")).collect();
    let mut body = String::new();
    for r in &rows {
        let cells: Vec<String> = (0..e.headers.len())
            .map(|i| r.try_get_unchecked::<String, _>(i).unwrap_or_default())
            .collect();
        let id = esc(&cells[0]);
        let tds: String = cells.iter().map(|c| format!("<td>{}</td>", esc(c))).collect();
        body += &format!(
            "<tr>{tds}<td><a class=\"btn\" href=\"/{k}/{id}/editar\">Editar</a> \
             <form class=\"inline\" method=\"post\" action=\"/{k}/{id}/eliminar\" \
             onsubmit=\"return confirm('¿Eliminar este registro?')\">\
             <button class=\"btn red\">Eliminar</button></form></td></tr>",
            k = e.key
        );
    }
    page(
        e.title,
        &format!(
            "<h1>{}</h1><p><a class=\"btn\" href=\"/{}/nuevo\">+ Nuevo</a></p>\
             <table><tr>{head}<th>Acciones</th></tr>{body}</table>",
            e.title, e.key
        ),
    )
    .into_response()
}


async fn form_html(
    db: &MySqlPool,
    e: &Entity,
    vals: &HashMap<String, String>,
    action: &str,
) -> Result<String, sqlx::Error> {
    let mut inputs = String::new();
    for f in e.fields {
        let v = vals.get(f.name).map(String::as_str).unwrap_or("");
        let input = match f.kind {
            Kind::Text => format!("<input name=\"{}\" value=\"{}\">", f.name, esc(v)),
            Kind::Email => format!("<input type=\"email\" name=\"{}\" value=\"{}\" required>", f.name, esc(v)),
            Kind::Number => format!("<input type=\"number\" step=\"0.01\" name=\"{}\" value=\"{}\" required>", f.name, esc(v)),
            Kind::Select(sql) => {
                let mut o = String::new();
                for r in sqlx::query(sql).fetch_all(db).await? {
                    let id: String = r.try_get_unchecked(0)?;
                    let label: String = r.try_get_unchecked(1)?;
                    let sel = if id == v { " selected" } else { "" };
                    o += &format!("<option value=\"{}\"{sel}>{}</option>", esc(&id), esc(&label));
                }
                format!("<select name=\"{}\" required>{o}</select>", f.name)
            }
            Kind::Choice(opts) => {
                let o: String = opts
                    .iter()
                    .map(|x| format!("<option{}>{x}</option>", if *x == v { " selected" } else { "" }))
                    .collect();
                format!("<select name=\"{}\">{o}</select>", f.name)
            }
        };
        inputs += &format!("<label>{}</label>{input}", f.label);
    }
    Ok(format!(
        "<h1>{}</h1><form class=\"card\" method=\"post\" action=\"{action}\">{inputs}<p>\
         <button class=\"btn\">Guardar</button> <a class=\"btn gray\" href=\"/{}\">Cancelar</a></p></form>",
        e.title, e.key
    ))
}


async fn new_form(State(db): State<MySqlPool>, Path(t): Path<String>) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    match form_html(&db, e, &HashMap::new(), &format!("/{}/crear", e.key)).await {
        Ok(h) => page(e.title, &h).into_response(),
        Err(err) => db_err(err),
    }
}

async fn create(
    State(db): State<MySqlPool>,
    Path(t): Path<String>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    let cols: Vec<&str> = e.fields.iter().map(|f| f.name).collect();
    let marks = vec!["?"; cols.len()].join(",");
    let sql = format!("INSERT INTO {} ({}) VALUES ({})", e.table, cols.join(","), marks);
    let mut q = sqlx::query(&sql);
    for f in e.fields {
        q = q.bind(form.get(f.name).cloned().unwrap_or_default());
    }
    match q.execute(&db).await {
        Ok(_) => Redirect::to(&format!("/{}", e.key)).into_response(),
        Err(err) => db_err(err),
    }
}

async fn edit_form(State(db): State<MySqlPool>, Path((t, id)): Path<(String, String)>) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    let cols: Vec<String> = e
        .fields
        .iter()
        .map(|f| format!("IFNULL(CAST({} AS CHAR),'')", f.name))
        .collect();
    let sql = format!("SELECT {} FROM {} WHERE id = ?", cols.join(","), e.table);
    let row = match sqlx::query(&sql).bind(&id).fetch_optional(&db).await {
        Ok(Some(r)) => r,
        Ok(None) => return error(StatusCode::NOT_FOUND, "Registro no encontrado"),
        Err(err) => return db_err(err),
    };
    let mut vals = HashMap::new();
    for (i, f) in e.fields.iter().enumerate() {
        vals.insert(f.name.to_string(), row.try_get_unchecked::<String, _>(i).unwrap_or_default());
    }
    match form_html(&db, e, &vals, &format!("/{}/{}/actualizar", e.key, esc(&id))).await {
        Ok(h) => page(e.title, &h).into_response(),
        Err(err) => db_err(err),
    }
}

async fn update(
    State(db): State<MySqlPool>,
    Path((t, id)): Path<(String, String)>,
    Form(form): Form<HashMap<String, String>>,
) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    let sets: Vec<String> = e.fields.iter().map(|f| format!("{} = ?", f.name)).collect();
    let sql = format!("UPDATE {} SET {} WHERE id = ?", e.table, sets.join(", "));
    let mut q = sqlx::query(&sql);
    for f in e.fields {
        q = q.bind(form.get(f.name).cloned().unwrap_or_default());
    }
    match q.bind(&id).execute(&db).await {
        Ok(_) => Redirect::to(&format!("/{}", e.key)).into_response(),
        Err(err) => db_err(err),
    }
}


async fn delete(State(db): State<MySqlPool>, Path((t, id)): Path<(String, String)>) -> Response {
    let Some(e) = find(&t) else { return error(StatusCode::NOT_FOUND, "Tabla no existe") };
    let sql = format!("DELETE FROM {} WHERE id = ?", e.table);
    match sqlx::query(&sql).bind(&id).execute(&db).await {
        Ok(_) => Redirect::to(&format!("/{}", e.key)).into_response(),
        Err(err) => error(
            StatusCode::CONFLICT,
            &format!("No se pudo eliminar (¿tiene registros relacionados?): {err}"),
        ),
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "mysql://root@127.0.0.1:3306/tienda".into());
    let db = MySqlPoolOptions::new().max_connections(5).connect(&url).await?;

    let app = Router::new()
        .route("/", get(index))
        .route("/:t", get(list))
        .route("/:t/nuevo", get(new_form))
        .route("/:t/crear", post(create))
        .route("/:t/:id/editar", get(edit_form))
        .route("/:t/:id/actualizar", post(update))
        .route("/:t/:id/eliminar", post(delete))
        .with_state(db);

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    println!("Servidor en http://localhost:3000");
    axum::serve(listener, app).await?;
    Ok(())
}
