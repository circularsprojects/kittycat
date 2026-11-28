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
    let mut pgp_signed = false;
    let preview: String = match file_type {
        mime::TEXT | mime::APPLICATION => {
            let mut content = String::new();
            match named_file.file().read_to_string(&mut content) {
                Ok(_) => {
                    let original_lines = content.lines().count();
                    let mut lines_buffer = Vec::new();
                    for line in content.lines() {
                        if line == "-----BEGIN PGP SIGNATURE-----" {
                            lines_buffer.push("<PGP signature trimmed. open the original file to view.>");
                            pgp_signed = true;
                            break;
                        }
                        lines_buffer.push(line);
                    }
                    let lines = match original_lines {
                        ..=25 => format!("{} lines", original_lines),
                        26.. => format!("{} lines **({} shown)**", original_lines, match lines_buffer.len() {
                            ..=25 => lines_buffer.len(),
                            26.. => 25,
                        }),
                    };
                    let trimmed = lines_buffer.into_iter().take(25).collect::<Vec<_>>().join("\n")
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
                        "content": "-# {}"
                    }}
                    "#, named_file.path().extension().unwrap_or_default().to_string_lossy().into_owned(), trimmed, lines)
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
                                    "content": "## {}{title}"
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
        "###, match pgp_signed {
            true => "🔏 ",
            false => "",
        }
    );

    HttpResponse::Ok().content_type("text/html").body(response.lines().into_iter().map(|s| s.trim().to_string()).collect::<Vec<_>>().join(""))
}
