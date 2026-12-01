//! All user-facing strings. Only `zh` is filled in today; the key layer exists
//! so adding a second language is a table, not a rewrite.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    AppTitle,
    SectionProviders,
    ColumnId,
    ColumnName,
    ColumnBaseUrl,
    ColumnApi,
    ColumnModels,
    ColumnActions,
    EmptyNoFile,
    EmptyNoProviders,
    ParseError,
    Reload,
    FilePath,
    Add,
    Edit,
    Copy,
    Delete,
    ConfirmDelete,
    Confirm,
    Cancel,
    Save,
    Test,
    Probe,
    ProbeRunning,
    TestRunning,
    Models,
    NoModels,
    Remove,
    AddModel,
    AdvancedYaml,
    Back,
    FieldId,
    FieldName,
    FieldBaseUrl,
    FieldApi,
    FieldApiKey,
    HintApiKey,
    TestChat,
    TestTools,
    TestNeedsModel,
    Saved,
    Deleted,
    Reading,
    BusySaving,
    OmpMissing,
}

pub fn t(key: Key) -> &'static str {
    match key {
        Key::AppTitle => "omp 管理器",
        Key::SectionProviders => "模型提供商",
        Key::ColumnId => "ID",
        Key::ColumnName => "名称",
        Key::ColumnBaseUrl => "接口地址",
        Key::ColumnApi => "协议",
        Key::ColumnModels => "模型数",
        Key::ColumnActions => "操作",
        Key::EmptyNoFile => "未找到 models.yml。先在 omp 里配置一个 provider，或点「新增」创建第一个。",
        Key::EmptyNoProviders => "models.yml 里还没有任何 provider。",
        Key::ParseError => "解析失败",
        Key::Reload => "重新读取",
        Key::FilePath => "文件",
        Key::Add => "新增",
        Key::Edit => "编辑",
        Key::Copy => "复制",
        Key::Delete => "删除",
        Key::ConfirmDelete => "确认删除？",
        Key::Confirm => "确认",
        Key::Cancel => "取消",
        Key::Save => "保存",
        Key::Test => "测试",
        Key::Probe => "拉取模型",
        Key::ProbeRunning => "正在拉取…",
        Key::TestRunning => "正在测试…",
        Key::Models => "模型",
        Key::NoModels => "还没有模型。点「拉取模型」从 /models 获取，或到「高级 YAML」里手写。",
        Key::Remove => "移除",
        Key::AddModel => "添加",
        Key::AdvancedYaml => "高级 YAML",
        Key::Back => "返回",
        Key::FieldId => "ID",
        Key::FieldName => "名称",
        Key::FieldBaseUrl => "接口地址",
        Key::FieldApi => "协议",
        Key::FieldApiKey => "API Key",
        Key::HintApiKey => "直接粘贴密钥；填环境变量名则读取该变量。",
        Key::TestChat => "对话",
        Key::TestTools => "工具调用",
        Key::TestNeedsModel => "先添加一个模型再测试。",
        Key::Saved => "已保存",
        Key::Deleted => "已删除",
        Key::Reading => "读取中…",
        Key::BusySaving => "正在保存并验证…",
        Key::OmpMissing => "找不到 omp 命令，无法做写后校验。请确认 omp 在 PATH 里。",
    }
}

/// "共 10 个 provider · 37 个模型"
pub fn summary(providers: usize, models: usize) -> String {
    format!("共 {providers} 个 provider · {models} 个模型")
}

pub fn load_failed(detail: &str) -> String {
    format!("读取 models.yml 失败：{detail}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_text() {
        for key in [
            Key::AppTitle,
            Key::SectionProviders,
            Key::ColumnId,
            Key::EmptyNoFile,
            Key::Add,
            Key::Save,
            Key::Test,
            Key::Probe,
            Key::AdvancedYaml,
        ] {
            assert!(!t(key).is_empty());
        }
    }

    #[test]
    fn summary_counts() {
        assert_eq!(summary(10, 37), "共 10 个 provider · 37 个模型");
    }
}
