//! Interface languages. The English text is the key; anything missing falls back to it.
use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Code and own name of every language. English is first, the rest follow the columns of `TABLE`.
pub const LANGUAGES: [(&str, &str); 10] = [
    ("en", "English"),
    ("pt", "Português"),
    ("es", "Español"),
    ("fr", "Français"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("zh", "中文"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("ru", "Русский"),
];

/// The setting value that follows the system.
pub const AUTO: &str = "auto";

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn set(code: &str) {
    CURRENT.store(index(code).unwrap_or(0), Ordering::SeqCst);
}

pub fn current() -> &'static str {
    LANGUAGES[CURRENT.load(Ordering::SeqCst)].0
}

/// Position of a language given a locale name such as `pt_BR.UTF-8` or `nb-NO`.
fn index(locale: &str) -> Option<usize> {
    let code = locale.split(['_', '-', '.', '@']).next().unwrap_or_default().to_ascii_lowercase();
    let code = match code.as_str() {
        "nb" | "nn" => "no",
        other => other,
    };
    LANGUAGES.iter().position(|l| l.0 == code)
}

/// The language the system asks for, English when it is not one of ours.
pub fn detect() -> &'static str {
    // Linux: the same variables, in the same order, as desktop programs use for messages
    if cfg!(all(unix, not(target_os = "macos"))) {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let locale = var("LC_ALL").or_else(|| var("LC_MESSAGES")).or_else(|| var("LANG"));
        if let Some(locale) = locale {
            // LANGUAGE is a preference list, ignored in the C locale
            if locale != "C" && locale != "POSIX" {
                if let Some(i) = var("LANGUAGE").and_then(|list| list.split(':').find_map(index)) {
                    return LANGUAGES[i].0;
                }
            }
            return LANGUAGES[index(&locale).unwrap_or(0)].0;
        }
    }
    LANGUAGES[sys_locale::get_locale().and_then(|l| index(&l)).unwrap_or(0)].0
}

/// Every text of the current language, keyed by the English one.
pub fn dictionary() -> std::collections::BTreeMap<&'static str, &'static str> {
    TABLE.iter().map(|entry| (entry.0, t(entry.0))).collect()
}

/// Translate a fixed piece of interface text.
pub fn t<'a>(english: &'a str) -> &'a str {
    let language = CURRENT.load(Ordering::SeqCst);
    if language == 0 {
        return english;
    }
    TABLE.iter().find(|entry| entry.0 == english).map_or(english, |entry| entry.1[language - 1])
}

/// Translate, then put the arguments where the `{}` are.
pub fn tf(english: &str, args: &[&dyn Display]) -> String {
    let mut parts = t(english).split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    let mut args = args.iter();
    for part in parts {
        if let Some(arg) = args.next() {
            out.push_str(&arg.to_string());
        }
        out.push_str(part);
    }
    out
}

/// Translate the progress messages of the downloader, keeping error details as they are.
pub fn progress(message: &str) -> String {
    match message.strip_prefix("Error: ") {
        Some(detail) => tf("Error: {}", &[&detail]),
        None => t(message).to_string(),
    }
}

// columns: pt, es, fr, nl, no, zh, ja, ko, ru
#[rustfmt::skip]
const TABLE: &[(&str, [&str; 9])] = &[
    // navigation and page headers
    ("Search", ["Pesquisar", "Buscar", "Rechercher", "Zoeken", "Søk", "搜索", "検索", "검색", "Поиск"]),
    ("Downloads", ["Transferências", "Descargas", "Téléchargements", "Downloads", "Nedlastinger", "下载", "ダウンロード", "다운로드", "Загрузки"]),
    ("Operations", ["Operações", "Operaciones", "Opérations", "Bewerkingen", "Operasjoner", "操作", "操作", "작업", "Операции"]),
    ("Settings", ["Definições", "Ajustes", "Paramètres", "Instellingen", "Innstillinger", "设置", "設定", "설정", "Настройки"]),
    ("Tools", ["Ferramentas", "Herramientas", "Outils", "Hulpmiddelen", "Verktøy", "工具", "ツール", "도구", "Сервис"]),
    ("Log", ["Registo", "Registro", "Journal", "Logboek", "Logg", "日志", "ログ", "로그", "Журнал"]),
    ("Find and download your music", ["Encontre e descarregue a sua música", "Encuentra y descarga tu música", "Trouvez et téléchargez votre musique", "Vind en download je muziek", "Finn og last ned musikken din", "查找并下载你的音乐", "音楽を見つけてダウンロード", "음악을 찾아 다운로드하세요", "Найдите и скачайте свою музыку"]),
    ("Search for songs, albums, or artists and download them with SpotDL Buddy.", ["Pesquise músicas, álbuns ou artistas e descarregue-os com o SpotDL Buddy.", "Busca canciones, álbumes o artistas y descárgalos con SpotDL Buddy.", "Cherchez des titres, albums ou artistes et téléchargez-les avec SpotDL Buddy.", "Zoek nummers, albums of artiesten en download ze met SpotDL Buddy.", "Søk etter sanger, album eller artister og last dem ned med SpotDL Buddy.", "搜索歌曲、专辑或艺术家，并用 SpotDL Buddy 下载。", "曲、アルバム、アーティストを検索して SpotDL Buddy でダウンロード。", "노래, 앨범, 아티스트를 검색해 SpotDL Buddy로 다운로드하세요.", "Ищите песни, альбомы и исполнителей и скачивайте их через SpotDL Buddy."]),
    ("Your downloads", ["As suas transferências", "Tus descargas", "Vos téléchargements", "Je downloads", "Dine nedlastinger", "你的下载", "ダウンロード一覧", "내 다운로드", "Ваши загрузки"]),
    ("Follow the progress of every song in the queue.", ["Acompanhe o progresso de cada música na fila.", "Sigue el progreso de cada canción de la cola.", "Suivez la progression de chaque titre de la file.", "Volg de voortgang van elk nummer in de wachtrij.", "Følg fremdriften for hver sang i køen.", "查看队列中每首歌曲的进度。", "キュー内の各曲の進行状況を確認できます。", "대기열에 있는 모든 곡의 진행 상황을 확인하세요.", "Следите за ходом загрузки каждой песни в очереди."]),
    ("Run an operation", ["Executar uma operação", "Ejecutar una operación", "Lancer une opération", "Een bewerking uitvoeren", "Kjør en operasjon", "执行操作", "操作を実行", "작업 실행", "Выполнить операцию"]),
    ("Download, save, sync, update metadata or print links.", ["Descarregar, guardar, sincronizar, atualizar metadados ou mostrar ligações.", "Descargar, guardar, sincronizar, actualizar metadatos o mostrar enlaces.", "Télécharger, enregistrer, synchroniser, mettre à jour les métadonnées ou afficher les liens.", "Downloaden, opslaan, synchroniseren, metadata bijwerken of links tonen.", "Last ned, lagre, synkroniser, oppdater metadata eller vis lenker.", "下载、保存、同步、更新元数据或输出链接。", "ダウンロード、保存、同期、メタデータ更新、リンク表示。", "다운로드, 저장, 동기화, 메타데이터 업데이트, 링크 출력.", "Скачать, сохранить, синхронизировать, обновить метаданные или вывести ссылки."]),
    ("Choose how songs are found, converted and named.", ["Escolha como as músicas são encontradas, convertidas e nomeadas.", "Elige cómo se buscan, convierten y nombran las canciones.", "Choisissez comment les titres sont trouvés, convertis et nommés.", "Kies hoe nummers worden gevonden, omgezet en benoemd.", "Velg hvordan sanger finnes, konverteres og navngis.", "选择歌曲的查找、转换和命名方式。", "曲の検索、変換、ファイル名の付け方を設定します。", "노래를 찾고 변환하고 이름 짓는 방법을 선택하세요.", "Выберите, как искать, конвертировать и называть песни."]),
    ("Install helpers, check for updates and create a config file.", ["Instale auxiliares, procure atualizações e crie um ficheiro de configuração.", "Instala complementos, busca actualizaciones y crea un archivo de configuración.", "Installez les utilitaires, cherchez des mises à jour et créez un fichier de configuration.", "Installeer hulpprogramma's, zoek updates en maak een configuratiebestand.", "Installer hjelpeprogrammer, se etter oppdateringer og lag en konfigurasjonsfil.", "安装辅助程序、检查更新并创建配置文件。", "補助プログラムの導入、更新の確認、設定ファイルの作成。", "보조 프로그램 설치, 업데이트 확인, 설정 파일 만들기.", "Установка программ, проверка обновлений и создание файла настроек."]),
    ("What SpotDL Buddy has been doing.", ["O que o SpotDL Buddy tem feito.", "Lo que SpotDL Buddy ha estado haciendo.", "Ce que SpotDL Buddy a fait.", "Wat SpotDL Buddy heeft gedaan.", "Hva SpotDL Buddy har gjort.", "SpotDL Buddy 的运行记录。", "SpotDL Buddy の動作記録です。", "SpotDL Buddy가 수행한 작업입니다.", "Что делал SpotDL Buddy."]),
    // search page
    ("Song name, Spotify or YouTube link, album:…", ["Nome da música, ligação do Spotify ou YouTube, album:…", "Canción, enlace de Spotify o YouTube, album:…", "Titre, lien Spotify ou YouTube, album:…", "Nummer, Spotify- of YouTube-link, album:…", "Sangnavn, Spotify- eller YouTube-lenke, album:…", "歌曲名、Spotify 或 YouTube 链接、album:…", "曲名、Spotify や YouTube のリンク、album:…", "곡 이름, Spotify 또는 YouTube 링크, album:…", "Название, ссылка Spotify или YouTube, album:…"]),
    ("Clear", ["Limpar", "Borrar", "Effacer", "Wissen", "Tøm", "清除", "消去", "지우기", "Очистить"]),
    ("{} songs found", ["{} músicas encontradas", "{} canciones encontradas", "{} titres trouvés", "{} nummers gevonden", "{} sanger funnet", "找到 {} 首歌曲", "{} 曲見つかりました", "{}곡을 찾았습니다", "Найдено песен: {}"]),
    ("{} favourites", ["{} favoritos", "{} favoritos", "{} favoris", "{} favorieten", "{} favoritter", "{} 首收藏", "お気に入り {} 曲", "즐겨찾기 {}곡", "Избранное: {}"]),
    ("Download all ({})", ["Descarregar tudo ({})", "Descargar todo ({})", "Tout télécharger ({})", "Alles downloaden ({})", "Last ned alle ({})", "全部下载（{}）", "すべてダウンロード（{}）", "모두 다운로드 ({})", "Скачать все ({})"]),
    ("Open link", ["Abrir ligação", "Abrir enlace", "Ouvrir le lien", "Link openen", "Åpne lenke", "打开链接", "リンクを開く", "링크 열기", "Открыть ссылку"]),
    ("Copy link", ["Copiar ligação", "Copiar enlace", "Copier le lien", "Link kopiëren", "Kopier lenke", "复制链接", "リンクをコピー", "링크 복사", "Копировать ссылку"]),
    ("Favourite", ["Favorito", "Favorito", "Favori", "Favoriet", "Favoritt", "收藏", "お気に入り", "즐겨찾기", "В избранное"]),
    ("Play", ["Reproduzir", "Reproducir", "Lecture", "Afspelen", "Spill av", "播放", "再生", "재생", "Воспроизведение"]),
    ("Playing {}", ["A reproduzir {}", "Reproduciendo {}", "Lecture de {}", "Speelt {}", "Spiller {}", "正在播放 {}", "再生中：{}", "재생 중: {}", "Играет: {}"]),
    ("Download", ["Descarregar", "Descargar", "Télécharger", "Downloaden", "Last ned", "下载", "ダウンロード", "다운로드", "Скачать"]),
    ("Downloaded {} of {}", ["Descarregadas {} de {}", "Descargadas {} de {}", "{} titres sur {} téléchargés", "{} van {} gedownload", "Lastet ned {} av {}", "已下载 {} / {}", "{} / {} 曲をダウンロードしました", "{} / {}곡 다운로드됨", "Скачано {} из {}"]),
    ("Could not save favourites: {}", ["Não foi possível guardar os favoritos: {}", "No se pudieron guardar los favoritos: {}", "Impossible d'enregistrer les favoris : {}", "Favorieten niet opgeslagen: {}", "Kunne ikke lagre favoritter: {}", "无法保存收藏：{}", "お気に入りを保存できません：{}", "즐겨찾기를 저장할 수 없습니다: {}", "Не удалось сохранить избранное: {}"]),
    ("{} failed: {}", ["{}: falhou: {}", "{}: error: {}", "{} : échec : {}", "{} mislukt: {}", "{} mislyktes: {}", "{}失败：{}", "{}に失敗しました：{}", "{} 실패: {}", "{}: ошибка: {}"]),
    ("{} crashed, see the terminal", ["{}: parou inesperadamente, veja o terminal", "{}: fallo inesperado, mira el terminal", "{} : arrêt inattendu, voir le terminal", "{} is gecrasht, zie de terminal", "{} krasjet, se terminalen", "{}崩溃了，请查看终端", "{}が異常終了しました。端末を確認してください", "{} 비정상 종료, 터미널을 확인하세요", "{}: сбой, смотрите терминал"]),
    // downloads page
    ("{}/{} complete", ["{}/{} concluídas", "{}/{} completadas", "{}/{} terminés", "{}/{} voltooid", "{}/{} fullført", "已完成 {}/{}", "{}/{} 完了", "{}/{} 완료", "Готово {}/{}"]),
    ("Cancel pending", ["Cancelar pendentes", "Cancelar pendientes", "Annuler les attentes", "Wachtende annuleren", "Avbryt ventende", "取消等待中", "待機中を中止", "대기 항목 취소", "Отменить ожидающие"]),
    ("No downloads are queued. Search for a song to begin.", ["Não há transferências na fila. Pesquise uma música para começar.", "No hay descargas en cola. Busca una canción para empezar.", "Aucun téléchargement en attente. Cherchez un titre pour commencer.", "Geen downloads in de wachtrij. Zoek een nummer om te beginnen.", "Ingen nedlastinger i køen. Søk etter en sang for å starte.", "下载队列为空。搜索一首歌曲开始吧。", "キューは空です。曲を検索して始めましょう。", "대기 중인 다운로드가 없습니다. 노래를 검색해 시작하세요.", "Очередь пуста. Найдите песню, чтобы начать."]),
    ("Open folder", ["Abrir pasta", "Abrir carpeta", "Ouvrir le dossier", "Map openen", "Åpne mappe", "打开文件夹", "フォルダーを開く", "폴더 열기", "Открыть папку"]),
    ("Processing", ["A processar", "Procesando", "Traitement", "Verwerken", "Behandler", "处理中", "処理中", "처리 중", "Обработка"]),
    ("Cancelled", ["Cancelada", "Cancelada", "Annulé", "Geannuleerd", "Avbrutt", "已取消", "中止しました", "취소됨", "Отменено"]),
    ("Skipped (explicit)", ["Ignorada (explícita)", "Omitida (explícita)", "Ignoré (explicite)", "Overgeslagen (expliciet)", "Hoppet over (eksplisitt)", "已跳过（含不当内容）", "スキップ（露骨な表現）", "건너뜀 (노골적 표현)", "Пропущено (откровенный текст)"]),
    ("Skipped (skip file)", ["Ignorada (ficheiro skip)", "Omitida (archivo skip)", "Ignoré (fichier skip)", "Overgeslagen (skip-bestand)", "Hoppet over (skip-fil)", "已跳过（skip 文件）", "スキップ（skip ファイル）", "건너뜀 (skip 파일)", "Пропущено (файл skip)"]),
    ("Skipped (exists)", ["Ignorada (já existe)", "Omitida (ya existe)", "Ignoré (existe déjà)", "Overgeslagen (bestaat al)", "Hoppet over (finnes)", "已跳过（已存在）", "スキップ（既に存在）", "건너뜀 (이미 있음)", "Пропущено (уже есть)"]),
    ("Skipped (different format)", ["Ignorada (outro formato)", "Omitida (otro formato)", "Ignoré (autre format)", "Overgeslagen (ander formaat)", "Hoppet over (annet format)", "已跳过（格式不同）", "スキップ（形式が異なる）", "건너뜀 (다른 형식)", "Пропущено (другой формат)"]),
    ("Getting lyrics", ["A obter a letra", "Obteniendo la letra", "Récupération des paroles", "Songtekst ophalen", "Henter sangtekst", "正在获取歌词", "歌詞を取得中", "가사 가져오는 중", "Получение текста"]),
    ("Metadata updated", ["Metadados atualizados", "Metadatos actualizados", "Métadonnées mises à jour", "Metadata bijgewerkt", "Metadata oppdatert", "元数据已更新", "メタデータを更新しました", "메타데이터 업데이트됨", "Метаданные обновлены"]),
    ("Searching", ["A pesquisar", "Buscando", "Recherche", "Zoeken", "Søker", "搜索中", "検索中", "검색 중", "Поиск"]),
    ("Downloading", ["A descarregar", "Descargando", "Téléchargement", "Downloaden", "Laster ned", "下载中", "ダウンロード中", "다운로드 중", "Загрузка"]),
    ("Converting", ["A converter", "Convirtiendo", "Conversion", "Omzetten", "Konverterer", "转换中", "変換中", "변환 중", "Конвертация"]),
    ("Embedding metadata", ["A incorporar metadados", "Incrustando metadatos", "Intégration des métadonnées", "Metadata insluiten", "Bygger inn metadata", "写入元数据", "メタデータを埋め込み中", "메타데이터 삽입 중", "Запись метаданных"]),
    ("Done", ["Concluída", "Completada", "Terminé", "Klaar", "Ferdig", "完成", "完了", "완료", "Готово"]),
    ("Error: {}", ["Erro: {}", "Error: {}", "Erreur : {}", "Fout: {}", "Feil: {}", "错误：{}", "エラー：{}", "오류: {}", "Ошибка: {}"]),
    // operations page
    ("Run any operation on one or more queries (one per line).", ["Execute qualquer operação sobre uma ou mais pesquisas (uma por linha).", "Ejecuta cualquier operación sobre una o más consultas (una por línea).", "Lancez une opération sur une ou plusieurs requêtes (une par ligne).", "Voer een bewerking uit op een of meer zoekopdrachten (één per regel).", "Kjør en operasjon på ett eller flere søk (ett per linje).", "对一个或多个查询执行操作（每行一个）。", "1 件以上のクエリに操作を実行します（1 行に 1 件）。", "하나 이상의 검색어에 작업을 실행합니다(한 줄에 하나).", "Выполните операцию для одного или нескольких запросов (по одному в строке)."]),
    ("Operation", ["Operação", "Operación", "Opération", "Bewerking", "Operasjon", "操作", "操作", "작업", "Операция"]),
    ("download", ["descarregar", "descargar", "télécharger", "downloaden", "last ned", "下载", "ダウンロード", "다운로드", "скачать"]),
    ("save", ["guardar", "guardar", "enregistrer", "opslaan", "lagre", "保存", "保存", "저장", "сохранить"]),
    ("sync", ["sincronizar", "sincronizar", "synchroniser", "synchroniseren", "synkroniser", "同步", "同期", "동기화", "синхронизировать"]),
    ("meta", ["metadados", "metadatos", "métadonnées", "metadata", "metadata", "元数据", "メタデータ", "메타데이터", "метаданные"]),
    ("url", ["ligações", "enlaces", "liens", "links", "lenker", "链接", "リンク", "링크", "ссылки"]),
    ("Download the songs and embed metadata.", ["Descarregar as músicas e incorporar os metadados.", "Descargar las canciones e incrustar los metadatos.", "Télécharger les titres et intégrer les métadonnées.", "De nummers downloaden en metadata insluiten.", "Last ned sangene og bygg inn metadata.", "下载歌曲并写入元数据。", "曲をダウンロードしてメタデータを埋め込みます。", "노래를 다운로드하고 메타데이터를 넣습니다.", "Скачать песни и записать метаданные."]),
    ("Save the songs' metadata to a .spotdl file.", ["Guardar os metadados das músicas num ficheiro .spotdl.", "Guardar los metadatos en un archivo .spotdl.", "Enregistrer les métadonnées dans un fichier .spotdl.", "De metadata opslaan in een .spotdl-bestand.", "Lagre sangenes metadata i en .spotdl-fil.", "将歌曲元数据保存到 .spotdl 文件。", "曲のメタデータを .spotdl ファイルに保存します。", "노래 메타데이터를 .spotdl 파일에 저장합니다.", "Сохранить метаданные песен в файл .spotdl."]),
    ("Keep a folder in step with a playlist. Give a query + sync file the first time, later just the .spotdl file.", ["Manter uma pasta igual a uma playlist. Na primeira vez indique a pesquisa e o ficheiro, depois só o .spotdl.", "Mantén una carpeta al día con una lista. La primera vez indica la consulta y el archivo; después solo el .spotdl.", "Garder un dossier à jour avec une playlist. La première fois, donnez la requête et le fichier, ensuite le .spotdl seul.", "Houd een map gelijk met een afspeellijst. Geef de eerste keer zoekopdracht en bestand, later alleen het .spotdl-bestand.", "Hold en mappe lik en spilleliste. Første gang oppgis søk og fil, senere bare .spotdl-filen.", "让文件夹与歌单保持一致。首次提供查询和同步文件，之后只需 .spotdl 文件。", "フォルダーをプレイリストに合わせます。初回はクエリと同期ファイル、以降は .spotdl ファイルのみ指定します。", "폴더를 재생목록과 맞춥니다. 처음에는 검색어와 파일을, 이후에는 .spotdl 파일만 지정하세요.", "Синхронизирует папку с плейлистом. В первый раз укажите запрос и файл, затем только файл .spotdl."]),
    ("Update the metadata of audio files or folders.", ["Atualizar os metadados de ficheiros de áudio ou pastas.", "Actualizar los metadatos de archivos de audio o carpetas.", "Mettre à jour les métadonnées de fichiers ou dossiers audio.", "De metadata van audiobestanden of mappen bijwerken.", "Oppdater metadata for lydfiler eller mapper.", "更新音频文件或文件夹的元数据。", "音声ファイルやフォルダーのメタデータを更新します。", "오디오 파일이나 폴더의 메타데이터를 업데이트합니다.", "Обновить метаданные аудиофайлов или папок."]),
    ("Print the download URL of each song (see Log).", ["Mostrar o URL de cada música (ver Registo).", "Mostrar la URL de cada canción (ver Registro).", "Afficher l'URL de chaque titre (voir Journal).", "De download-URL van elk nummer tonen (zie Logboek).", "Vis nedlastings-URL for hver sang (se Logg).", "输出每首歌曲的下载链接（见日志）。", "各曲のダウンロード URL を表示します（ログを参照）。", "각 곡의 다운로드 URL을 출력합니다(로그 참조).", "Вывести ссылку на загрузку каждой песни (см. журнал)."]),
    ("Add files…", ["Adicionar ficheiros…", "Añadir archivos…", "Ajouter des fichiers…", "Bestanden toevoegen…", "Legg til filer…", "添加文件…", "ファイルを追加…", "파일 추가…", "Добавить файлы…"]),
    ("Add folder…", ["Adicionar pasta…", "Añadir carpeta…", "Ajouter un dossier…", "Map toevoegen…", "Legg til mappe…", "添加文件夹…", "フォルダーを追加…", "폴더 추가…", "Добавить папку…"]),
    ("Save file", ["Ficheiro de destino", "Archivo de guardado", "Fichier de sauvegarde", "Opslagbestand", "Lagringsfil", "保存文件", "保存ファイル", "저장 파일", "Файл сохранения"]),
    ("Choose…", ["Escolher…", "Elegir…", "Choisir…", "Kiezen…", "Velg…", "选择…", "選択…", "선택…", "Выбрать…"]),
    ("Run", ["Executar", "Ejecutar", "Lancer", "Uitvoeren", "Kjør", "运行", "実行", "실행", "Запустить"]),
    ("{} finished", ["{}: concluído", "{}: terminado", "{} : terminé", "{} voltooid", "{} fullført", "{}已完成", "{}が完了しました", "{} 완료", "{}: завершено"]),
    // settings page
    ("Language", ["Idioma", "Idioma", "Langue", "Taal", "Språk", "语言", "言語", "언어", "Язык"]),
    ("Automatic (system)", ["Automático (sistema)", "Automático (sistema)", "Automatique (système)", "Automatisch (systeem)", "Automatisk (system)", "自动（跟随系统）", "自動（システム）", "자동 (시스템)", "Автоматически (система)"]),
    ("No font for this language was found, showing English.", ["Não há tipo de letra para este idioma; a mostrar inglês.", "No hay fuente para este idioma; se muestra en inglés.", "Aucune police pour cette langue ; affichage en anglais.", "Geen lettertype voor deze taal gevonden; Engels wordt getoond.", "Fant ingen skrift for dette språket; viser engelsk.", "未找到该语言的字体，显示英语。", "この言語のフォントがないため英語で表示します。", "이 언어의 글꼴이 없어 영어로 표시합니다.", "Нет шрифта для этого языка, показан английский."]),
    ("Apply", ["Aplicar", "Aplicar", "Appliquer", "Toepassen", "Bruk", "应用", "適用", "적용", "Применить"]),
    ("Apply and save to config.json", ["Aplicar e guardar em config.json", "Aplicar y guardar en config.json", "Appliquer et enregistrer dans config.json", "Toepassen en opslaan in config.json", "Bruk og lagre i config.json", "应用并保存到 config.json", "適用して config.json に保存", "적용하고 config.json에 저장", "Применить и сохранить в config.json"]),
    ("Reset to defaults", ["Repor predefinições", "Restablecer valores", "Valeurs par défaut", "Standaardwaarden herstellen", "Tilbakestill til standard", "恢复默认", "既定値に戻す", "기본값으로 복원", "Сбросить настройки"]),
    ("Settings applied", ["Definições aplicadas", "Ajustes aplicados", "Paramètres appliqués", "Instellingen toegepast", "Innstillingene er tatt i bruk", "设置已应用", "設定を適用しました", "설정이 적용되었습니다", "Настройки применены"]),
    ("Saved {}", ["Guardado em {}", "Guardado en {}", "Enregistré dans {}", "Opgeslagen: {}", "Lagret {}", "已保存 {}", "{} を保存しました", "{} 저장됨", "Сохранено: {}"]),
    ("Could not save: {}", ["Não foi possível guardar: {}", "No se pudo guardar: {}", "Impossible d'enregistrer : {}", "Opslaan mislukt: {}", "Kunne ikke lagre: {}", "无法保存：{}", "保存できません：{}", "저장할 수 없습니다: {}", "Не удалось сохранить: {}"]),
    ("Output", ["Saída", "Salida", "Sortie", "Uitvoer", "Utdata", "输出", "出力", "출력", "Вывод"]),
    ("Output template", ["Modelo de nome", "Plantilla de salida", "Modèle de sortie", "Uitvoersjabloon", "Filnavnmal", "输出模板", "出力テンプレート", "출력 템플릿", "Шаблон имени"]),
    ("Choose output folder…", ["Escolher pasta de destino…", "Elegir carpeta de salida…", "Choisir le dossier de sortie…", "Uitvoermap kiezen…", "Velg utdatamappe…", "选择输出文件夹…", "出力フォルダーを選択…", "출력 폴더 선택…", "Выбрать папку…"]),
    ("Format", ["Formato", "Formato", "Format", "Formaat", "Format", "格式", "形式", "형식", "Формат"]),
    ("Bitrate", ["Taxa de bits", "Tasa de bits", "Débit", "Bitrate", "Bitrate", "比特率", "ビットレート", "비트레이트", "Битрейт"]),
    ("Overwrite", ["Substituir", "Sobrescribir", "Écraser", "Overschrijven", "Overskriv", "覆盖", "上書き", "덮어쓰기", "Перезапись"]),
    ("Restrict filenames", ["Limitar nomes de ficheiro", "Restringir nombres", "Restreindre les noms", "Bestandsnamen beperken", "Begrens filnavn", "限制文件名字符", "ファイル名を制限", "파일 이름 제한", "Ограничить имена файлов"]),
    ("(none)", ["(nenhum)", "(ninguno)", "(aucun)", "(geen)", "(ingen)", "（无）", "（なし）", "(없음)", "(нет)"]),
    ("Max filename length", ["Comprimento máx. do nome", "Longitud máx. del nombre", "Longueur max. du nom", "Max. lengte bestandsnaam", "Maks filnavnlengde", "文件名最大长度", "ファイル名の最大長", "파일 이름 최대 길이", "Макс. длина имени"]),
    ("M3U file", ["Ficheiro M3U", "Archivo M3U", "Fichier M3U", "M3U-bestand", "M3U-fil", "M3U 文件", "M3U ファイル", "M3U 파일", "Файл M3U"]),
    ("Save file (.spotdl)", ["Ficheiro (.spotdl)", "Archivo (.spotdl)", "Fichier (.spotdl)", "Opslagbestand (.spotdl)", "Lagringsfil (.spotdl)", "保存文件 (.spotdl)", "保存ファイル (.spotdl)", "저장 파일 (.spotdl)", "Файл (.spotdl)"]),
    ("Archive file", ["Ficheiro de arquivo", "Archivo histórico", "Fichier d'archive", "Archiefbestand", "Arkivfil", "存档文件", "アーカイブファイル", "아카이브 파일", "Файл архива"]),
    ("Save errors to", ["Guardar erros em", "Guardar errores en", "Enregistrer les erreurs dans", "Fouten opslaan in", "Lagre feil til", "错误保存到", "エラーの保存先", "오류 저장 위치", "Сохранять ошибки в"]),
    ("Detect formats", ["Detetar formatos", "Detectar formatos", "Détecter les formats", "Formaten detecteren", "Oppdag formater", "检测格式", "検出する形式", "감지할 형식", "Искать форматы"]),
    ("ID3 separator", ["Separador ID3", "Separador ID3", "Séparateur ID3", "ID3-scheidingsteken", "ID3-skilletegn", "ID3 分隔符", "ID3 区切り文字", "ID3 구분자", "Разделитель ID3"]),
    ("comma separated", ["separados por vírgulas", "separados por comas", "séparés par des virgules", "gescheiden door komma's", "kommadelt", "用逗号分隔", "カンマ区切り", "쉼표로 구분", "через запятую"]),
    ("Sources", ["Fontes", "Fuentes", "Sources", "Bronnen", "Kilder", "来源", "ソース", "소스", "Источники"]),
    ("Audio providers", ["Fontes de áudio", "Proveedores de audio", "Sources audio", "Audiobronnen", "Lydkilder", "音频来源", "音源", "오디오 제공처", "Источники аудио"]),
    ("Lyrics providers", ["Fontes de letras", "Proveedores de letras", "Sources de paroles", "Songtekstbronnen", "Sangtekstkilder", "歌词来源", "歌詞の取得元", "가사 제공처", "Источники текстов"]),
    ("Genius token", ["Token do Genius", "Token de Genius", "Jeton Genius", "Genius-token", "Genius-token", "Genius 令牌", "Genius トークン", "Genius 토큰", "Токен Genius"]),
    ("Search query template", ["Modelo de pesquisa", "Plantilla de búsqueda", "Modèle de recherche", "Zoeksjabloon", "Søkemal", "搜索模板", "検索テンプレート", "검색어 템플릿", "Шаблон запроса"]),
    ("Album type", ["Tipo de álbum", "Tipo de álbum", "Type d'album", "Albumtype", "Albumtype", "专辑类型", "アルバムの種類", "앨범 유형", "Тип альбома"]),
    ("Ignore albums", ["Ignorar álbuns", "Ignorar álbumes", "Albums ignorés", "Albums negeren", "Ignorer album", "忽略的专辑", "除外するアルバム", "제외할 앨범", "Пропускать альбомы"]),
    ("Behaviour", ["Comportamento", "Comportamiento", "Comportement", "Gedrag", "Oppførsel", "行为", "動作", "동작", "Поведение"]),
    ("Threads", ["Tarefas em paralelo", "Hilos", "Tâches parallèles", "Threads", "Tråder", "线程数", "スレッド数", "스레드 수", "Потоки"]),
    ("Filter results", ["Filtrar resultados", "Filtrar resultados", "Filtrer les résultats", "Resultaten filteren", "Filtrer resultater", "过滤结果", "結果を絞り込む", "결과 필터링", "Фильтровать результаты"]),
    ("Only verified results", ["Só resultados verificados", "Solo resultados verificados", "Résultats vérifiés uniquement", "Alleen geverifieerde resultaten", "Kun verifiserte resultater", "仅已认证结果", "認証済みの結果のみ", "인증된 결과만", "Только проверенные результаты"]),
    ("Preload URLs (save)", ["Obter URLs antes (guardar)", "Precargar URL (guardar)", "Précharger les URL (enregistrement)", "URL's vooraf laden (opslaan)", "Forhåndslast URL-er (lagre)", "预加载链接（保存时）", "URL を事前取得（保存）", "URL 미리 불러오기 (저장)", "Заранее получать ссылки (сохранение)"]),
    ("SponsorBlock", ["SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock", "SponsorBlock"]),
    ("Generate .lrc files", ["Criar ficheiros .lrc", "Generar archivos .lrc", "Créer des fichiers .lrc", ".lrc-bestanden maken", "Lag .lrc-filer", "生成 .lrc 文件", ".lrc ファイルを作成", ".lrc 파일 생성", "Создавать файлы .lrc"]),
    ("Skip explicit songs", ["Ignorar músicas explícitas", "Omitir canciones explícitas", "Ignorer les titres explicites", "Expliciete nummers overslaan", "Hopp over eksplisitte sanger", "跳过含不当内容的歌曲", "露骨な表現の曲をスキップ", "노골적인 곡 건너뛰기", "Пропускать откровенные песни"]),
    ("Skip album art", ["Sem capa do álbum", "Omitir carátula", "Sans pochette", "Albumhoes overslaan", "Hopp over albumbilde", "不嵌入专辑封面", "アルバムアートを付けない", "앨범 아트 제외", "Без обложки"]),
    ("Fetch whole albums", ["Obter álbuns completos", "Obtener álbumes completos", "Récupérer les albums entiers", "Hele albums ophalen", "Hent hele album", "获取整张专辑", "アルバム全体を取得", "앨범 전체 가져오기", "Загружать альбомы целиком"]),
    ("Playlist numbering", ["Numeração da playlist", "Numeración de la lista", "Numérotation de la playlist", "Afspeellijstnummering", "Spillelistenummerering", "按歌单编号", "プレイリスト順の番号", "재생목록 번호 매기기", "Нумерация по плейлисту"]),
    ("Playlist numbering, keep track cover", ["Numeração, manter capa da faixa", "Numeración, conservar carátula", "Numérotation, garder la pochette du titre", "Nummering, trackhoes behouden", "Nummerering, behold sporets bilde", "按歌单编号并保留原封面", "番号付けし曲のカバーは維持", "번호 매기기, 곡 커버 유지", "Нумерация, сохранять обложку трека"]),
    ("Scan for existing songs", ["Procurar músicas existentes", "Buscar canciones existentes", "Détecter les titres existants", "Bestaande nummers zoeken", "Søk etter eksisterende sanger", "扫描已有歌曲", "既存の曲を検索", "기존 곡 검색", "Искать уже скачанные"]),
    ("Use YouTube Music data", ["Usar dados do YouTube Music", "Usar datos de YouTube Music", "Utiliser les données YouTube Music", "YouTube Music-gegevens gebruiken", "Bruk data fra YouTube Music", "使用 YouTube Music 数据", "YouTube Music の情報を使う", "YouTube Music 정보 사용", "Данные из YouTube Music"]),
    ("Add unavailable to m3u/archive", ["Juntar indisponíveis ao m3u/arquivo", "Añadir no disponibles al m3u/archivo", "Ajouter les indisponibles au m3u/archive", "Niet-beschikbare in m3u/archief opnemen", "Ta med utilgjengelige i m3u/arkiv", "将不可用歌曲加入 m3u/存档", "取得不可の曲も m3u/アーカイブに追加", "받을 수 없는 곡도 m3u/아카이브에 추가", "Добавлять недоступные в m3u/архив"]),
    ("Force metadata update", ["Forçar atualização de metadados", "Forzar actualización de metadatos", "Forcer la mise à jour des métadonnées", "Metadata-update forceren", "Tving oppdatering av metadata", "强制更新元数据", "メタデータを強制更新", "메타데이터 강제 업데이트", "Принудительно обновлять метаданные"]),
    ("Redownload (meta)", ["Voltar a descarregar (meta)", "Volver a descargar (meta)", "Retélécharger (meta)", "Opnieuw downloaden (meta)", "Last ned på nytt (meta)", "重新下载（元数据操作）", "再ダウンロード（meta）", "다시 다운로드 (meta)", "Скачать заново (meta)"]),
    ("Sync without deleting", ["Sincronizar sem eliminar", "Sincronizar sin borrar", "Synchroniser sans supprimer", "Synchroniseren zonder verwijderen", "Synkroniser uten å slette", "同步时不删除", "削除せずに同期", "삭제 없이 동기화", "Синхронизация без удаления"]),
    ("Sync removes .lrc", ["Sincronizar remove .lrc", "Sincronizar borra .lrc", "La synchro supprime les .lrc", "Synchroniseren verwijdert .lrc", "Synkronisering fjerner .lrc", "同步时删除 .lrc", "同期で .lrc も削除", "동기화 시 .lrc 삭제", "Синхронизация удаляет .lrc"]),
    ("Create .skip files", ["Criar ficheiros .skip", "Crear archivos .skip", "Créer des fichiers .skip", ".skip-bestanden maken", "Lag .skip-filer", "创建 .skip 文件", ".skip ファイルを作成", ".skip 파일 만들기", "Создавать файлы .skip"]),
    ("Respect .skip files", ["Respeitar ficheiros .skip", "Respetar archivos .skip", "Respecter les fichiers .skip", ".skip-bestanden respecteren", "Følg .skip-filer", "遵循 .skip 文件", ".skip ファイルに従う", ".skip 파일 따르기", "Учитывать файлы .skip"]),
    ("Print errors at the end", ["Mostrar erros no fim", "Mostrar errores al final", "Afficher les erreurs à la fin", "Fouten aan het einde tonen", "Vis feil til slutt", "结束时显示错误", "最後にエラーを表示", "끝에 오류 표시", "Показывать ошибки в конце"]),
    ("Use official Web API", ["Usar a API Web oficial", "Usar la API web oficial", "Utiliser l'API Web officielle", "Officiële Web API gebruiken", "Bruk offisielt Web API", "使用官方 Web API", "公式 Web API を使う", "공식 Web API 사용", "Официальный Web API"]),
    ("Log in (user auth)", ["Iniciar sessão (utilizador)", "Iniciar sesión (usuario)", "Se connecter (utilisateur)", "Inloggen (gebruiker)", "Logg inn (bruker)", "登录（用户授权）", "ログイン（ユーザー認証）", "로그인 (사용자 인증)", "Вход (аккаунт пользователя)"]),
    ("Headless", ["Sem navegador", "Sin navegador", "Sans navigateur", "Zonder browser", "Uten nettleser", "无浏览器模式", "ブラウザーなし", "브라우저 없이", "Без браузера"]),
    ("No cache", ["Sem cache", "Sin caché", "Sans cache", "Geen cache", "Uten hurtigbuffer", "不使用缓存", "キャッシュなし", "캐시 사용 안 함", "Без кэша"]),
    ("Use cache file", ["Usar ficheiro de cache", "Usar archivo de caché", "Utiliser le fichier cache", "Cachebestand gebruiken", "Bruk hurtigbufferfil", "使用缓存文件", "キャッシュファイルを使う", "캐시 파일 사용", "Использовать файл кэша"]),
    ("Client id", ["ID do cliente", "ID de cliente", "ID client", "Client-ID", "Klient-ID", "客户端 ID", "クライアント ID", "클라이언트 ID", "ID клиента"]),
    ("Client secret", ["Segredo do cliente", "Secreto de cliente", "Secret client", "Clientgeheim", "Klienthemmelighet", "客户端密钥", "クライアントシークレット", "클라이언트 시크릿", "Секрет клиента"]),
    ("Auth token", ["Token de autenticação", "Token de autenticación", "Jeton d'authentification", "Authenticatietoken", "Autentiseringstoken", "认证令牌", "認証トークン", "인증 토큰", "Токен авторизации"]),
    ("Token cache path", ["Caminho da cache do token", "Ruta de caché del token", "Chemin du cache du jeton", "Pad van tokencache", "Sti til tokenbuffer", "令牌缓存路径", "トークンキャッシュのパス", "토큰 캐시 경로", "Путь к кэшу токена"]),
    ("Max retries", ["Máx. de tentativas", "Reintentos máximos", "Tentatives max.", "Max. pogingen", "Maks antall forsøk", "最大重试次数", "最大再試行回数", "최대 재시도", "Макс. повторов"]),
    ("Programs and network", ["Programas e rede", "Programas y red", "Programmes et réseau", "Programma's en netwerk", "Programmer og nettverk", "程序与网络", "プログラムとネットワーク", "프로그램 및 네트워크", "Программы и сеть"]),
    ("ffmpeg arguments", ["Argumentos do ffmpeg", "Argumentos de ffmpeg", "Arguments ffmpeg", "ffmpeg-argumenten", "ffmpeg-argumenter", "ffmpeg 参数", "ffmpeg の引数", "ffmpeg 인수", "Аргументы ffmpeg"]),
    ("yt-dlp arguments", ["Argumentos do yt-dlp", "Argumentos de yt-dlp", "Arguments yt-dlp", "yt-dlp-argumenten", "yt-dlp-argumenter", "yt-dlp 参数", "yt-dlp の引数", "yt-dlp 인수", "Аргументы yt-dlp"]),
    ("Cookie file", ["Ficheiro de cookies", "Archivo de cookies", "Fichier de cookies", "Cookiebestand", "Informasjonskapselfil", "Cookie 文件", "Cookie ファイル", "쿠키 파일", "Файл cookie"]),
    ("Proxy (http://ip:port)", ["Proxy (http://ip:porta)", "Proxy (http://ip:puerto)", "Proxy (http://ip:port)", "Proxy (http://ip:poort)", "Proxy (http://ip:port)", "代理 (http://ip:端口)", "プロキシ (http://ip:port)", "프록시 (http://ip:port)", "Прокси (http://ip:порт)"]),
    ("Log level", ["Nível de registo", "Nivel de registro", "Niveau de journalisation", "Logniveau", "Loggnivå", "日志级别", "ログレベル", "로그 수준", "Уровень журнала"]),
    // tools page
    ("Download FFmpeg", ["Descarregar FFmpeg", "Descargar FFmpeg", "Télécharger FFmpeg", "FFmpeg downloaden", "Last ned FFmpeg", "下载 FFmpeg", "FFmpeg をダウンロード", "FFmpeg 다운로드", "Скачать FFmpeg"]),
    ("Downloading FFmpeg", ["A descarregar FFmpeg", "Descargando FFmpeg", "Téléchargement de FFmpeg", "FFmpeg downloaden", "Laster ned FFmpeg", "正在下载 FFmpeg", "FFmpeg をダウンロード中", "FFmpeg 다운로드 중", "Загрузка FFmpeg"]),
    ("FFmpeg downloaded to {}", ["FFmpeg descarregado para {}", "FFmpeg descargado en {}", "FFmpeg téléchargé dans {}", "FFmpeg gedownload naar {}", "FFmpeg lastet ned til {}", "FFmpeg 已下载到 {}", "FFmpeg を {} に保存しました", "FFmpeg 다운로드 위치: {}", "FFmpeg скачан в {}"]),
    ("Download Deno", ["Descarregar Deno", "Descargar Deno", "Télécharger Deno", "Deno downloaden", "Last ned Deno", "下载 Deno", "Deno をダウンロード", "Deno 다운로드", "Скачать Deno"]),
    ("Downloading Deno", ["A descarregar Deno", "Descargando Deno", "Téléchargement de Deno", "Deno downloaden", "Laster ned Deno", "正在下载 Deno", "Deno をダウンロード中", "Deno 다운로드 중", "Загрузка Deno"]),
    ("Deno downloaded to {}", ["Deno descarregado para {}", "Deno descargado en {}", "Deno téléchargé dans {}", "Deno gedownload naar {}", "Deno lastet ned til {}", "Deno 已下载到 {}", "Deno を {} に保存しました", "Deno 다운로드 위치: {}", "Deno скачан в {}"]),
    ("Check for updates", ["Procurar atualizações", "Buscar actualizaciones", "Rechercher des mises à jour", "Controleren op updates", "Se etter oppdateringer", "检查更新", "更新を確認", "업데이트 확인", "Проверить обновления"]),
    ("Checking for updates", ["A procurar atualizações", "Buscando actualizaciones", "Recherche de mises à jour", "Controleren op updates", "Ser etter oppdateringer", "正在检查更新", "更新を確認中", "업데이트 확인 중", "Проверка обновлений"]),
    ("No updates available.", ["Não há atualizações.", "No hay actualizaciones.", "Aucune mise à jour disponible.", "Geen updates beschikbaar.", "Ingen oppdateringer.", "没有可用更新。", "更新はありません。", "업데이트가 없습니다.", "Обновлений нет."]),
    ("New version available: {}", ["Nova versão disponível: {}", "Nueva versión disponible: {}", "Nouvelle version disponible : {}", "Nieuwe versie beschikbaar: {}", "Ny versjon tilgjengelig: {}", "有新版本：{}", "新しいバージョン：{}", "새 버전: {}", "Доступна новая версия: {}"]),
    ("Generate default config.json (overwrites)", ["Criar config.json predefinido (substitui)", "Generar config.json por defecto (sobrescribe)", "Créer le config.json par défaut (écrase)", "Standaard config.json maken (overschrijft)", "Lag standard config.json (overskriver)", "生成默认 config.json（覆盖）", "既定の config.json を作成（上書き）", "기본 config.json 생성 (덮어씀)", "Создать config.json по умолчанию (заменит)"]),
    ("Config file generated at {}", ["Ficheiro de configuração criado em {}", "Configuración creada en {}", "Fichier de configuration créé : {}", "Configuratiebestand gemaakt: {}", "Konfigurasjonsfil laget: {}", "配置文件已生成：{}", "設定ファイルを作成しました：{}", "설정 파일 생성됨: {}", "Файл настроек создан: {}"]),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translations_are_complete() {
        for (english, all) in TABLE {
            for text in all {
                assert!(!text.is_empty(), "{english}");
                assert_eq!(text.matches("{}").count(), english.matches("{}").count(), "{english}: {text}");
            }
            assert_eq!(TABLE.iter().filter(|e| e.0 == *english).count(), 1, "duplicate {english}");
        }
    }

    #[test]
    fn every_literal_in_the_window_is_translated() {
        let source = include_str!("gui.rs");
        for start in ["t(\"", "tf(\""] {
            for (at, _) in source.match_indices(start) {
                if source[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
                    continue;
                }
                let key = source[at + start.len()..].split('"').next().unwrap();
                assert!(TABLE.iter().any(|e| e.0 == key), "no translation for {key}");
            }
        }
    }

    #[test]
    fn locales_map_to_languages() {
        for (locale, code) in [("pt_BR.UTF-8", "pt"), ("nb_NO", "no"), ("zh-Hans-CN", "zh"), ("ko_KR", "ko")] {
            assert_eq!(LANGUAGES[index(locale).unwrap()].0, code);
        }
        assert_eq!(index("de_DE"), None);
    }
}
