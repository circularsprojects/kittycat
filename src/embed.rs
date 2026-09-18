use std::io::Read;
use std::os::unix::fs::MetadataExt;
use actix_files::NamedFile;
use actix_web::{mime, HttpResponse};
use bytesize::ByteSize;
use log::{error, info};

pub(crate) async fn discord_component_handler(named_file: NamedFile, url: String) -> HttpResponse {
    info!("Handling Discord component for file: {}", named_file.path().display());
    let title = named_file.path().file_name().unwrap_or_default().to_string_lossy();
    let file_size = ByteSize::b(named_file.metadata().size()).to_string();
    let file_type = named_file.content_type().type_();
    let preview: String = match file_type {
        mime::TEXT | mime::APPLICATION => {
            let mut content = String::new();
            match named_file.file().read_to_string(&mut content) {
                Ok(_) => {
                    let trimmed = content.lines().take(25).collect::<Vec<_>>().join("\n")
                        .replace("\\", "\\\\")
                        .replace("`", "\\`")
                        .replace("\"", "\\\"")
                        .replace("\n", "\\n")
                        .replace("\t", "\\t");
                    format!(r#"{{
                        "type": 10,
                        "content": "```{}\n{}```"
                    }},
                    {{
                        "type": 10,
                        "content": "-# {} lines"
                    }}
                    "#, named_file.path().extension().unwrap_or_default().to_string_lossy().into_owned(), trimmed, content.lines().count())
                },
                Err(e) => {
                    error!("Failed to read file: {}. Error: {}", named_file.path().display(), e);
                    r#"{
                        "type": 10,
                        "content": "A preview is unavailable for this file type."
                    }"#.parse().unwrap()
                }
            }
        }
        mime::IMAGE | mime::VIDEO => {
            format!(r#"{{
                "type": 12,
                "items": [
                    {{
                        "media": {{
                            "url": "{}"
                        }},
                        "description": null,
                        "spoiler": false
                    }}
                ]
            }}"#, format!("{}?raw", url))
        }
        _ => {
            r#"{
                "type": 10,
                "content": "A preview is unavailable for this file type."
            }"#.parse().unwrap()
        }
    };

    let response = format!(
        r###"
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta property="og:title" content="{title} - {file_size}" />
                <meta property="og:description" content="A fancy component preview is not available for this file." />
                <meta property="og:url" content="{url}" />
                <script id="discord:component-embed" type="application/json">
                    {{
                        "component": {{
                            "type": 17,
                            "accent_color": null,
                            "spoiler": false,
                            "components": [
                                {{
                                    "type": 10,
                                    "content": "## {title}"
                                }},
                                {preview},
                                {{
                                    "type": 9,
                                    "components": [
                                        {{
                                            "type": 10,
                                            "content": "{file_size}"
                                        }}
                                    ],
                                    "accessory": {{
                                        "type": 2,
                                        "style": 5,
                                        "url": "{url}",
                                        "label": "Open"
                                    }}
                                }}
                            ]
                        }}
                    }}
                </script>
            </head>
            <body>
                <p>ahhh you shouldnt be here. set your user agent back to something normal.</p>
            </body>
        </html>
        "###
    );

    HttpResponse::Ok().content_type("text/html").body(response)
}
