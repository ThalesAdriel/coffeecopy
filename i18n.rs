//! Interface languages. English is the native language of the app: the English text is
//! the lookup key, and every other language maps it to a translation.
//!
//! Terminology follows the official Windows / Microsoft localization:
//!   Clipboard history  ru «Журнал буфера обмена»  zh «剪贴板历史记录»  ja «クリップボードの履歴»
//!   Settings           ru «Параметры»             zh «设置»            ja «設定»
//!   Paste / Delete     ru «Вставить» / «Удалить»  zh «粘贴» / «删除»    ja «貼り付け» / «削除»
//!   Light theme / Accent color  ru «Светлая» / «Акцентный цвет»  zh «浅色» / «强调色»  ja «ライト» / «アクセント カラー»
//! (see support.microsoft.com "Using the clipboard", ru-ru / zh-cn / ja-jp).

pub const LANG_NAMES: [&str; 5] = ["English", "Português", "Русский", "中文", "日本語"];

/// Face used for the UI text in each language (CJK needs a CJK UI font).
pub fn font_face(lang: usize) -> &'static str {
    match lang {
        3 => "Microsoft YaHei UI",
        4 => "Yu Gothic UI",
        _ => "Segoe UI",
    }
}

pub fn tr(lang: usize, key: &'static str) -> &'static str {
    if !(1..=4).contains(&lang) {
        return key;
    }
    TRANSLATIONS.iter().find(|(k, _)| *k == key)
        .map_or(key, |(_, values)| values[lang - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_keys() {
        let mut seen = std::collections::HashSet::new();
        for (key, _) in TRANSLATIONS {
            assert!(seen.insert(key), "duplicate key {key}");
        }
    }

    #[test]
    fn no_empty_translations() {
        for (key, values) in TRANSLATIONS {
            for (i, value) in values.iter().enumerate() {
                assert!(!value.trim().is_empty());
                assert_eq!(tr(i + 1, key), *value);
            }
        }
    }
}

// English key followed by Portuguese, Russian, Chinese and Japanese.
static TRANSLATIONS: &[(&str, [&str; 4])] = &[
    ("History", ["Histórico", "Журнал", "历史记录", "履歴"]),
    ("Favorites", ["Favoritos", "Избранное", "收藏夹", "お気に入り"]),
    ("Settings", ["Configurações", "Параметры", "设置", "設定"]),
    ("Appearance", ["Aparência", "Оформление", "外观", "外観"]),
    ("Window", ["Janela", "Окно", "窗口", "ウィンドウ"]),
    ("Sounds", ["Sons", "Звуки", "声音", "サウンド"]),
    ("General", ["Geral", "Общие", "常规", "全般"]),
    ("Behavior", ["Comportamento", "Поведение", "行为", "動作"]),
    ("Keybinds", ["Teclas", "Клавиши", "快捷键", "ショートカット"]),
    ("Data", ["Dados", "Данные", "数据", "データ"]),
    ("Theme", ["Tema", "Тема", "主题", "テーマ"]),
    ("Dark", ["Escuro", "Тёмная", "深色", "ダーク"]),
    ("OLED black", ["OLED preto", "OLED чёрная", "OLED 纯黑", "OLED ブラック"]),
    ("Crimson", ["Carmesim", "Багровая", "绯红", "クリムゾン"]),
    ("Transparency (blends with blur)", ["Transparência (mistura com o blur)", "Прозрачность (смешивается с размытием)", "透明度（与模糊混合）", "透明度（ぼかしとブレンド）"]),
    ("Window transparency", ["Transparência da janela", "Прозрачность окна", "窗口透明度", "ウィンドウの透明度"]),
    ("Blur behind the window", ["Desfoque (blur) atrás da janela", "Размытие фона за окном", "窗口背景模糊", "ウィンドウ背景のぼかし"]),
    ("Corner radius", ["Arredondamento dos cantos", "Радиус скругления углов", "圆角半径", "角の丸み"]),
    ("Compact mode (narrow window, no preview)", ["Modo compacto (janela estreita, sem prévia)", "Компактный режим (узкое окно, без просмотра)", "紧凑模式（窄窗口，无预览）", "コンパクトモード（狭いウィンドウ、プレビューなし）"]),
    ("Where the window opens", ["Onde a janela abre", "Где открывается окно", "窗口打开位置", "ウィンドウを開く位置"]),
    ("Center", ["Centro", "По центру", "居中", "中央"]),
    ("Cursor", ["Cursor", "У курсора", "鼠标指针处", "カーソル位置"]),
    ("Top", ["Topo", "Сверху", "顶部", "上部"]),
    ("Corner", ["Canto", "В углу", "右下角", "右下"]),
    ("Animation effects", ["Animação", "Эффекты анимации", "动画效果", "アニメーション効果"]),
    ("Animate opening, closing and tabs", ["Animar abertura, fechamento e abas", "Анимировать открытие, закрытие и вкладки", "为打开、关闭和标签页添加动画", "開く・閉じる・タブ切り替えをアニメーション化"]),
    ("Fade", ["Esmaecer", "Затухание", "淡入淡出", "フェード"]),
    ("Slide up", ["Subir", "Вверх", "上滑", "上へスライド"]),
    ("Slide down", ["Descer", "Вниз", "下滑", "下へスライド"]),
    ("Sound pack", ["Pacote de sons", "Набор звуков", "音效包", "サウンドパック"]),
    ("Listen", ["Ouvir", "Прослушать", "试听", "試聴"]),
    ("New", ["Novo", "Новый", "新内容", "新規"]),
    ("Repeat", ["Repetido", "Повтор", "重复", "繰り返し"]),
    ("Seen before", ["Já copiado", "Уже копировали", "已复制过", "コピー済み"]),
    ("Paste", ["Colar", "Вставка", "粘贴", "貼り付け"]),
    ("Sound volume", ["Volume dos sons", "Громкость звуков", "音量", "サウンドの音量"]),
    ("Mute (no sounds when copying)", ["Silenciar (sem sons ao copiar)", "Выключить звук (без звуков при копировании)", "静音（复制时不播放声音）", "ミュート（コピー時に音を鳴らさない）"]),
    ("Play a sound when pasting", ["Tocar um som ao colar", "Звук при вставке", "粘贴时播放声音", "貼り付け時にサウンドを再生"]),
    ("Startup", ["Inicialização", "Автозагрузка", "启动", "スタートアップ"]),
    ("Start with Windows", ["Iniciar com o Windows", "Запускать вместе с Windows", "随 Windows 启动", "Windows の起動時に開始"]),
    ("Use instead of the Windows Win+V", ["Usar no lugar do Win+V do Windows", "Использовать вместо Win+V в Windows", "替代 Windows 的 Win+V", "Windows の Win+V の代わりに使用"]),
    ("Turn off Windows clipboard history", ["Desativar o histórico do Windows", "Отключить журнал буфера обмена Windows", "关闭 Windows 剪贴板历史记录", "Windows のクリップボードの履歴をオフにする"]),
    ("When choosing a history item", ["Ao escolher um item do histórico", "При выборе элемента журнала", "选择历史记录项时", "履歴の項目を選択したとき"]),
    ("Paste on select (off: copy only)", ["Colar ao selecionar (desligado: só copia)", "Вставлять при выборе (выкл.: только копировать)", "选择时直接粘贴（关闭：仅复制）", "選択時に貼り付け（オフ：コピーのみ）"]),
    ("How to confirm with the mouse", ["Como confirmar com o mouse", "Как подтверждать мышью", "鼠标确认方式", "マウスでの確定方法"]),
    ("Double click", ["Duplo clique", "Двойной щелчок", "双击", "ダブルクリック"]),
    ("Single click", ["Um clique", "Один щелчок", "单击", "シングルクリック"]),
    ("Language", ["Idioma", "Язык", "语言", "言語"]),
    ("Global shortcut to open: {k}", ["Atalho global para abrir: {k}", "Глобальное сочетание для открытия: {k}", "全局打开快捷键：{k}", "開くためのグローバル ショートカット：{k}"]),
    ("{n} items in history  ·  {f} favorites", ["{n} itens no histórico  ·  {f} favoritos", "Элементов в журнале: {n}  ·  в избранном: {f}", "历史记录 {n} 项  ·  收藏 {f} 项", "履歴 {n} 件  ·  お気に入り {f} 件"]),
    ("Clear history (keeps favorites)", ["Limpar histórico (mantém favoritos)", "Очистить журнал (избранное сохранится)", "清除历史记录（保留收藏）", "履歴を消去（お気に入りは残ります）"]),
    ("Click again to confirm", ["Clique de novo para confirmar", "Нажмите ещё раз для подтверждения", "再次点击以确认", "もう一度クリックして確定"]),
    ("Credits", ["Créditos", "Благодарности", "致谢", "クレジット"]),
    ("Sounds (opengameart.org): Kenney, Brandon Morris, PWL, starninjas, Cockatrice, Little Robot / the 8-bit and Hi-Tech packs (CC0) and Nicole Marie T (CC BY 4.0).\nIcons: Font Awesome Free 7 (CC BY 4.0).", ["Sons (opengameart.org): Kenney, Brandon Morris, PWL, starninjas, Cockatrice, Little Robot / pacotes 8-bit e Hi-Tech (CC0) e Nicole Marie T (CC BY 4.0).\nÍcones: Font Awesome Free 7 (CC BY 4.0).", "Звуки (opengameart.org): Kenney, Brandon Morris, PWL, starninjas, Cockatrice, Little Robot / наборы 8-bit и Hi-Tech (CC0) и Nicole Marie T (CC BY 4.0).\nЗначки: Font Awesome Free 7 (CC BY 4.0).", "声音（opengameart.org）：Kenney、Brandon Morris、PWL、starninjas、Cockatrice、Little Robot / 8-bit 和 Hi-Tech 音效包（CC0）以及 Nicole Marie T（CC BY 4.0）。\n图标：Font Awesome Free 7（CC BY 4.0）。", "サウンド (opengameart.org)：Kenney、Brandon Morris、PWL、starninjas、Cockatrice、Little Robot / 8-bit と Hi-Tech のパック (CC0)、Nicole Marie T (CC BY 4.0)。\nアイコン：Font Awesome Free 7 (CC BY 4.0)。"]),
    ("No items", ["Nenhum item", "Нет элементов", "没有项目", "項目がありません"]),
    ("[Image {s}]", ["[Imagem {s}]", "[Изображение {s}]", "[图像 {s}]", "[画像 {s}]"]),
    ("paste", ["cola", "вставить", "粘贴", "貼り付け"]),
    ("copy", ["copia", "копировать", "复制", "コピー"]),
    ("favorite", ["favorita", "в избранное", "收藏", "お気に入り"]),
    ("delete", ["apaga", "удалить", "删除", "削除"]),
    ("switch tab", ["troca de aba", "вкладка", "切换标签页", "タブ切替"]),
    ("close", ["fecha", "закрыть", "关闭", "閉じる"]),
    ("Open history", ["Abrir histórico", "Открыть журнал", "打开历史记录", "履歴を開く"]),
    ("Mute", ["Silenciar", "Выключить звук", "静音", "ミュート"]),
    ("Exit", ["Sair", "Выход", "退出", "終了"]),
    ("{k} opens the history", ["{k} abre o histórico", "{k} — открыть журнал", "{k} 打开历史记录", "{k} で履歴を開く"]),
    ("Camera / cards", ["Câmera / cartas", "Камера / карты", "相机 / 纸牌", "カメラ / カード"]),
    ("Paper / pages", ["Papel / páginas", "Бумага / страницы", "纸张 / 翻页", "紙 / ページ"]),
    ("Corporate", ["Corporativo", "Корпоративный", "商务", "ビジネス"]),
    ("8-bit / Arcade", ["8-bit / Arcade", "8-бит / Аркада", "8 位 / 街机", "8ビット / アーケード"]),
    ("Click a shortcut, then press the new key combination.", ["Clique em um atalho e pressione a nova combinação de teclas.", "Щёлкните сочетание, затем нажмите новую комбинацию клавиш.", "点击一个快捷键，然后按下新的组合键。", "ショートカットをクリックし、新しいキーの組み合わせを押してください。"]),
    ("Open CoffeeCopy (global)", ["Abrir o CoffeeCopy (global)", "Открыть CoffeeCopy (глобально)", "打开 CoffeeCopy（全局）", "CoffeeCopy を開く（グローバル）"]),
    ("Favorite item", ["Favoritar item", "Добавить в избранное", "收藏项目", "お気に入りに追加"]),
    ("Delete item", ["Apagar item", "Удалить элемент", "删除项目", "項目を削除"]),
    ("Next tab", ["Próxima aba", "Следующая вкладка", "下一个标签页", "次のタブ"]),
    ("Press keys… (Esc cancels)", ["Pressione as teclas… (Esc cancela)", "Нажмите клавиши… (Esc — отмена)", "请按键…（Esc 取消）", "キーを押してください…（Esc でキャンセル）"]),
    ("Already used by “{a}”", ["Já usado por “{a}”", "Уже используется: «{a}»", "已被“{a}”使用", "「{a}」で使用中です"]),
    ("Could not register this shortcut: another app is using it.", ["Não foi possível registrar este atalho: outro app já o usa.", "Не удалось зарегистрировать сочетание: его использует другое приложение.", "无法注册此快捷键：已被其他应用占用。", "このショートカットを登録できません。ほかのアプリが使用しています。"]),
    ("Use a modifier key (Ctrl, Shift, Alt or Win) with this key.", ["Use uma tecla modificadora (Ctrl, Shift, Alt ou Win) com esta tecla.", "Для этой клавиши нужна клавиша-модификатор (Ctrl, Shift, Alt или Win).", "此按键需要搭配修饰键（Ctrl、Shift、Alt 或 Win）。", "このキーには修飾キー（Ctrl、Shift、Alt、Win）が必要です。"]),
    ("Reset to defaults", ["Restaurar padrões", "Сбросить по умолчанию", "恢复默认设置", "既定値に戻す"]),
    ("Enter, Esc, the arrow keys and Ctrl+A are fixed.", ["Enter, Esc, as setas e Ctrl+A são fixos.", "Enter, Esc, стрелки и Ctrl+A изменить нельзя.", "Enter、Esc、方向键和 Ctrl+A 不可更改。", "Enter、Esc、方向キー、Ctrl+A は変更できません。"]),
    ("Light", ["Claro", "Светлая", "浅色", "ライト"]),
    ("Text", ["Texto", "Текст", "文本", "テキスト"]),
    ("Images", ["Imagens", "Изображения", "图像", "画像"]),
    ("Today", ["Hoje", "Сегодня", "今天", "今日"]),
    ("Accent color", ["Cor de destaque", "Акцентный цвет", "强调色", "アクセント カラー"]),
    ("Automatic cleanup", ["Limpeza automática", "Автоматическая очистка", "自动清理", "自動クリーンアップ"]),
    ("Delete old items automatically", ["Apagar itens antigos automaticamente", "Автоматически удалять старые элементы", "自动删除旧项目", "古い項目を自動的に削除"]),
    ("1 week", ["1 semana", "1 неделя", "1 周", "1 週間"]),
    ("1 month", ["1 mês", "1 месяц", "1 个月", "1 か月"]),
    ("3 months", ["3 meses", "3 месяца", "3 个月", "3 か月"]),
    ("1 year", ["1 ano", "1 год", "1 年", "1 年"]),
    ("{n} items are older than this. Favorites are never deleted.", ["{n} itens são mais antigos que isso. Os favoritos nunca são apagados.", "Старше этого срока: {n}. Избранное никогда не удаляется.", "超过此期限的项目：{n} 项。收藏项永远不会被删除。", "この期間より古い項目：{n} 件。お気に入りは削除されません。"]),
    ("Shortcut unavailable", ["Atalho indisponível", "Сочетание недоступно", "快捷键不可用", "ショートカットを使用できません"]),
    ("{k} is already used by another app. Choose another shortcut in Settings → Keybinds.", ["{k} já é usado por outro app. Escolha outro atalho em Configurações → Teclas.", "{k} уже используется другим приложением. Выберите другое сочетание в разделе «Параметры» → «Клавиши».", "{k} 已被其他应用占用。请在“设置 → 快捷键”中选择其他快捷键。", "{k} はほかのアプリで使用されています。「設定 → ショートカット」で別のショートカットを選んでください。"]),
];
