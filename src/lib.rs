use postgres_types::{ToSql, Type};
use worker::{postgres_tls::PassthroughTls, *};

#[derive(Debug, ToSql)]
#[postgres(name = "image")]
struct Image {
    name: String,
    width: i32,
    height: i32,
}

#[derive(Debug, ToSql)]
#[postgres(name = "meta")]
struct Meta {
    title: String,
    authors: Vec<String>,
    tags: Vec<String>,
    images: Vec<Image>, // array of a composite type, nested inside another composite array
}

#[event(fetch)]
async fn fetch(_req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let hyperdrive = env.hyperdrive("HYPERDRIVE")?;
    let config = hyperdrive
        .connection_string()
        .parse::<tokio_postgres::Config>()
        .map_err(|e| Error::RustError(format!("config parse: {e}")))?;
    let socket = Socket::builder()
        .secure_transport(SecureTransport::StartTls)
        .connect(hyperdrive.host(), hyperdrive.port())?;
    let (client, connection) = config
        .connect_raw(socket, PassthroughTls)
        .await
        .map_err(|e| Error::RustError(format!("pg connect: {e}")))?;
    wasm_bindgen_futures::spawn_local(async move {
        if let Err(e) = connection.await {
            console_error!("pg connection error: {e}");
        }
    });

    // 1) prepare succeeds — type resolution over Hyperdrive is fine
    let stmt = client
        .prepare("SELECT $1::meta[]")
        .await
        .map_err(|e| Error::RustError(format!("prepare: {e:?}")))?;
    let meta_array_ty: Type = stmt.params()[0].clone();

    // Single row, single image — payload size is NOT the issue
    let metas = vec![Meta {
        title: "t1".into(),
        authors: vec!["a1".into()],
        tags: vec!["tag1".into()],
        images: vec![Image {
            name: "k1".into(),
            width: 100,
            height: 100,
        }],
    }];

    // 2) sending the value closes the connection: Err(Closed), no DbError
    let res = client
        .query_typed("SELECT $1::meta[]", &[(&metas, meta_array_ty)])
        .await;

    Response::ok(format!("{res:?}"))
}
