use std::collections::HashMap;
use fastnbt::Value;
use serde::{Deserialize, Serialize};
use std::io::Read;
use flate2::read::GzDecoder;
use flate2::read::ZlibDecoder;

// Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn get_os_type() -> String {
    std::env::consts::OS.to_string()
}

// 带类型信息的结构，用于返回给前端（递归定义）
#[derive(Serialize, Debug)]
struct ValueWithType {
    #[serde(rename = "nbteditor_data_type")]
    value_type: String,
    #[serde(rename = "nbteditor_data_value")]
    value: SerializableValue,
}

// 可序列化的值枚举，包含类型信息
#[derive(Serialize, Debug)]
#[serde(untagged)]
enum SerializableValue {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    String(String),
    ByteArray(Vec<i8>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
    List(Vec<ValueWithType>),
    Compound(HashMap<String, ValueWithType>),
}

// 为 Value 实现获取类型名称和转换的方法
impl ValueWithType {
    fn from_value(value: Value) -> Self {
        let (type_name, serializable_value) = match value {
            Value::Byte(v) => ("Byte".to_string(), SerializableValue::Byte(v)),
            Value::Short(v) => ("Short".to_string(), SerializableValue::Short(v)),
            Value::Int(v) => ("Int".to_string(), SerializableValue::Int(v)),
            Value::Long(v) => ("Long".to_string(), SerializableValue::Long(v)),
            Value::Float(v) => ("Float".to_string(), SerializableValue::Float(v)),
            Value::Double(v) => ("Double".to_string(), SerializableValue::Double(v)),
            Value::ByteArray(v) => ("ByteArray".to_string(), SerializableValue::ByteArray(v.to_vec())),
            Value::String(v) => ("String".to_string(), SerializableValue::String(v)),
            Value::IntArray(v) => ("IntArray".to_string(), SerializableValue::IntArray(v.to_vec())),
            Value::LongArray(v) => ("LongArray".to_string(), SerializableValue::LongArray(v.to_vec())),
            Value::List(v) => {
                let converted_list: Vec<ValueWithType> = v
                    .into_iter()
                    .map(ValueWithType::from_value)
                    .collect();
                ("List".to_string(), SerializableValue::List(converted_list))
            }
            Value::Compound(v) => {
                let converted_compound: HashMap<String, ValueWithType> = v
                    .into_iter()
                    .map(|(k, val)| (k, ValueWithType::from_value(val)))
                    .collect();
                ("Compound".to_string(), SerializableValue::Compound(converted_compound))
            }
        };

        ValueWithType {
            value_type: type_name,
            value: serializable_value,
        }
    }
}

// 带类型信息的结构，用于返回给前端
// 顶层NBT数据结构
#[derive(Serialize, Debug)]
struct NbtData {
    #[serde(flatten)]
    content: HashMap<String, ValueWithType>,
}

// 处理 MCA 文件的函数 - 解析完整的区块数据
fn parse_mca_file(bytes: &[u8]) -> Result<Value, String> {
    // MCA 文件头部是 8KB (8192 bytes)
    if bytes.len() < 8192 {
        return Err("Invalid MCA file: too small".to_string());
    }

    // 创建一个包含 MCA 文件信息的 Compound
    let mut mca_info = HashMap::new();

    // 添加文件基本信息
    mca_info.insert("file_type".to_string(), Value::String("MCA Region File".to_string()));
    mca_info.insert("file_size".to_string(), Value::Int(bytes.len() as i32));
    mca_info.insert("sectors_count".to_string(), Value::Int(((bytes.len() + 4095) / 4096) as i32));

    // 读取位置表信息 (前 4KB)
    let mut chunks = Vec::new();

    for i in 0..1024 {
        let offset = i * 4;
        if offset + 4 <= bytes.len() {
            let sector_location = ((bytes[offset] as u32) << 16)
                | ((bytes[offset + 1] as u32) << 8)
                | (bytes[offset + 2] as u32);
            let sector_count = bytes[offset + 3] as u32;

            let chunk_x = i % 32;
            let chunk_z = i / 32;

            if sector_location != 0 && sector_count != 0 {
                // 计算实际字节偏移
                let byte_offset = sector_location as usize * 4096;

                // 确保偏移量有效
                if byte_offset + 5 <= bytes.len() {
                    // 读取区块长度（4字节大端）
                    let chunk_length = ((bytes[byte_offset] as u32) << 24)
                        | ((bytes[byte_offset + 1] as u32) << 16)
                        | ((bytes[byte_offset + 2] as u32) << 8)
                        | (bytes[byte_offset + 3] as u32);

                    // 读取压缩类型（1字节）
                    let compression_type = bytes[byte_offset + 4];

                    // 计算数据开始位置和结束位置
                    let data_start = byte_offset + 5;
                    let data_end = data_start + (chunk_length as usize) - 1;

                    // 确保数据范围有效
                    if data_end <= bytes.len() {
                        // 尝试解压缩并解析区块数据
                        let chunk_data_result = parse_chunk_data(
                            &bytes[data_start..data_end],
                            compression_type
                        );

                        let mut chunk_info = HashMap::new();
                        chunk_info.insert("chunk_x".to_string(), Value::Int(chunk_x as i32));
                        chunk_info.insert("chunk_z".to_string(), Value::Int(chunk_z as i32));
                        chunk_info.insert("sector_location".to_string(), Value::Int(sector_location as i32));
                        chunk_info.insert("sector_count".to_string(), Value::Int(sector_count as i32));
                        chunk_info.insert("byte_offset".to_string(), Value::Int(byte_offset as i32));
                        chunk_info.insert("chunk_data_length".to_string(), Value::Int(chunk_length as i32));
                        chunk_info.insert("compression_type".to_string(), Value::Byte(compression_type as i8));

                        match chunk_data_result {
                            Ok(chunk_nbt) => {
                                chunk_info.insert("status".to_string(), Value::String("parsed".to_string()));
                                chunk_info.insert("data".to_string(), chunk_nbt);
                            }
                            Err(e) => {
                                chunk_info.insert("status".to_string(), Value::String("error".to_string()));
                                chunk_info.insert("error".to_string(), Value::String(e));
                            }
                        }
                        chunks.push(Value::Compound(chunk_info));
                    }
                }
            }
        }
    }

    mca_info.insert("chunks".to_string(), Value::List(chunks));

    // 读取时间戳表信息 (4KB-8KB)
    let mut timestamps = Vec::new();

    for i in 0..1024 {
        let offset = 4096 + i * 4;
        if offset + 4 <= bytes.len() {
            let timestamp = ((bytes[offset] as u32) << 24)
                | ((bytes[offset + 1] as u32) << 16)
                | ((bytes[offset + 2] as u32) << 8)
                | (bytes[offset + 3] as u32);

            if timestamp != 0 {
                let chunk_x = i % 32;
                let chunk_z = i / 32;

                timestamps.push(Value::Compound({
                    let mut ts = HashMap::new();
                    ts.insert("chunk_x".to_string(), Value::Int(chunk_x as i32));
                    ts.insert("chunk_z".to_string(), Value::Int(chunk_z as i32));
                    ts.insert("timestamp".to_string(), Value::Int(timestamp as i32));
                    ts.insert("timestamp_hex".to_string(), Value::String(format!("0x{:08X}", timestamp)));
                    ts
                }));
            }
        }
    }

    mca_info.insert("chunk_timestamps".to_string(), Value::List(timestamps));

    Ok(Value::Compound(mca_info))
}


// 解析单个区块数据
fn parse_chunk_data(data: &[u8], compression_type: u8) -> Result<Value, String> {
    match compression_type {
        1 => {
            // GZip 压缩
            let cursor = std::io::Cursor::new(data);
            let mut decoder = GzDecoder::new(cursor);
            let mut decompressed = Vec::new();
            decoder.read_to_end(&mut decompressed)
                .map_err(|e| format!("GZip decompression error: {}", e))?;
            fastnbt::from_bytes::<Value>(&decompressed)
                .map_err(|e| format!("NBT parsing error: {}", e))
        }
        2 => {
            // Zlib 压缩
            let cursor = std::io::Cursor::new(data);
            let mut decoder = ZlibDecoder::new(cursor);
            let mut decompressed = Vec::new();
            decoder.read_to_end(&mut decompressed)
                .map_err(|e| format!("Zlib decompression error: {}", e))?;
            fastnbt::from_bytes::<Value>(&decompressed)
                .map_err(|e| format!("NBT parsing error: {}", e))
        }
        _ => Err(format!("Unsupported compression type: {}", compression_type))
    }
}

#[tauri::command]
fn open_file(file: &str) -> Result<String, String> {
    println!("Opening file: {}", file);
    match std::fs::File::open(file) {
        Ok(target_file) => {
            println!("File opened successfully");
            let mut decoder = GzDecoder::new(target_file);
            let mut bytes = vec![];
            let result = decoder.read_to_end(&mut bytes);

            let nbt_value = match result {
                Ok(_) => {
                    println!("Decompression successful");
                    // 检查是否为 MCA 文件
                    if file.ends_with(".mca") {
                        parse_mca_file(&bytes)?
                    } else {
                        fastnbt::from_bytes::<Value>(&bytes)
                            .map_err(|e| format!("NBT parsing error: {}", e))?
                    }
                }
                Err(e) => {
                    // 如果解压失败，尝试直接读取未压缩的文件
                    println!("Decompression failed, trying to read as uncompressed: {}", e);
                    bytes.clear();
                    let mut raw_file = std::fs::File::open(file)
                        .map_err(|e| format!("File open error: {}", e))?;
                    raw_file.read_to_end(&mut bytes)
                        .map_err(|e| format!("File read error: {}", e))?;

                    // 检查是否为 MCA 文件
                    if file.ends_with(".mca") {
                        parse_mca_file(&bytes)?
                    } else {
                        fastnbt::from_bytes::<Value>(&bytes)
                            .map_err(|e| format!("NBT parsing error: {}", e))?
                    }
                }
            };

            // 根据根节点类型处理数据
            let content = match nbt_value {
                // 如果根节点是Compound，展开其内容
                Value::Compound(compound_map) => {
                    compound_map.into_iter().map(|(k, v)| {
                        (k, ValueWithType::from_value(v))
                    }).collect()
                }
                // 如果根节点是其他类型，将其作为单一值处理
                _ => {
                    let mut map = HashMap::new();
                    map.insert("root".to_string(), ValueWithType::from_value(nbt_value));
                    map
                }
            };

            let result = NbtData { content };

            println!("File parsed successfully");

            // 转换为 JSON 并处理可能的序列化错误
            serde_json::to_string_pretty(&result)
                .map_err(|e| format!("JSON serialization error: {}", e))
        }
        Err(e) => Err(format!("File open error: {}", e)),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![greet, get_os_type, open_file])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
