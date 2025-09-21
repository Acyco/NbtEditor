<script setup lang="ts">
import {invoke} from "@tauri-apps/api/core";
import {open} from '@tauri-apps/plugin-dialog';
import {homeDir} from '@tauri-apps/api/path';
import {ElMessage} from "element-plus";
import {ref, nextTick} from "vue";


/*
const greetMsg = ref("");
const name = ref("");
async function _greet() {
  // Learn more about Tauri commands at https://tauri.app/develop/calling-rust/
  greetMsg.value = await invoke("greet", { name: name.value });
}*/
// 创建响应式变量来存储数据
const nbtData = ref<any>(null)
const loading = ref(false)
const treeData = ref<any[]>([])

async function openFile() {
  // 清空之前的数据
  nbtData.value = null;
  treeData.value = [];

  // 强制更新 DOM，确保 Tree 组件被清空
  await nextTick();

  // 区分系统
  const homeDirectory = await homeDir();
  const osType = await invoke("get_os_type");
  console.log("Home directory:", homeDirectory);
  console.log("osType:", osType)

  let defaultPath = ""
  if (osType === "macos") {
    // macOS: 确保路径格式正确
    const cleanHomeDir = homeDirectory.replace(/\/$/, '');
    defaultPath = `${cleanHomeDir}/Library/Application Support/minecraft`;
  } else if (osType === "linux") {
    const cleanHomeDir = homeDirectory.replace(/\/$/, '');
    defaultPath = `${cleanHomeDir}/.minecraft`;
  } else if (osType === "windows") {
    const cleanHomeDir = homeDirectory.replace(/\\$/, '');
    defaultPath = `${cleanHomeDir}\\AppData\\Roaming\\.minecraft`;
  }

  defaultPath = `${defaultPath}/saves`

  console.log("defaultPath:", defaultPath)
  const file = await open({
    multiple: false,
    directory: false,
    defaultPath: defaultPath
  });
  console.log("Selected file:", file)
  if (!file) {
    return
  }
  try {
    loading.value = true;
    // 获取文件的 ArrayBuffer
    const lat = await invoke("open_file", {file: file});

    nbtData.value = JSON.parse(lat as string);

    // 转换为树形数据结构
    treeData.value = convertToTreeData(nbtData.value);
    console.log(nbtData.value);
    //
    // 显示成功消息
    ElMessage.success('File opened successfully');
  } catch (error: any) {
    ElMessage.error('Error opening file: ' + (error.message || error));
    console.error("Error opening file: ", error);
    console.error("Error stack:", error.stack);
  } finally {
    loading.value = false;
  }
}

// 转换 NBT 数据为树形结构
function convertToTreeData(data: any, parentPath = ''): any[] {
  if (!data) return [];

  // 对键进行排序，忽略大小写
  const sortedKeys = Object.keys(data).sort((a, b) => {
    return a.localeCompare(b, undefined, {sensitivity: 'base'});
  });

  return sortedKeys.map(key => {
    const item = data[key];
    const currentPath = parentPath ? `${parentPath}.${key}` : key;

    // 基础节点信息
    const treeNode: any = {
      id: currentPath,
      label: key,
      type: item.nbteditor_data_type,
      value: item.nbteditor_data_value,
      children: []
    };

    // 根据类型处理子节点
    switch (item.nbteditor_data_type) {
      case 'Compound':
        // 递归处理 Compound 的子元素
        treeNode.children = convertToTreeData(item.nbteditor_data_value, currentPath);
        break;

      case 'List':
        // 处理 List 元素
        treeNode.children = item.nbteditor_data_value.map((listItem: any, index: number) => {
          const listPath = `${currentPath}[${index}]`;
          const listNode: any = {
            id: listPath,
            label: `[${index}]`,
            type: listItem.nbteditor_data_type,
            value: listItem.nbteditor_data_value,
            children: [],
            displayValue: getDisplayValue(listItem)
          };
          // 如果列表项是 Compound 或 List，继续递归
          if (listItem.nbteditor_data_type === 'Compound' || listItem.nbteditor_data_type === 'List') {
            listNode.children = convertToTreeData(listItem.nbteditor_data_value, listPath);
          }
          return listNode;
        });
        break;
    }

    // 为节点添加显示值
    treeNode.displayValue = getDisplayValue(item);

    return treeNode;
  });
}

// 获取显示值
function getDisplayValue(item: any): string {
  if (!item) return '';

  switch (item.nbteditor_data_type) {
    case 'Byte':
    case 'Short':
    case 'Int':
    case 'Long':
    case 'Float':
    case 'Double':
      return item.nbteditor_data_value.toString();
    case 'String':
      return `"${item.nbteditor_data_value}"`;
    case 'List':
    case 'Compound':
      var length = Object.keys(item.nbteditor_data_value || {}).length;
      if (length === 0) return ''
      if (length === 1) {
        return `1 entry`;
      }
      return `${length} entries`;
    case 'ByteArray':
      if (item.nbteditor_data_value.length === 0) {
        return "[ByteArray empty]";
      } else if (item.nbteditor_data_value.length <= 16) {
        return `[ByteArray ${item.nbteditor_data_value.join(', ')}]`;
      } else {
        const firstElements = item.nbteditor_data_value.slice(0, 10).join(', ');
        const lastElements = item.nbteditor_data_value.slice(-5).join(', ');
        return `[ByteArray ${firstElements}, ... (${item.nbteditor_data_value.length - 15} more), ${lastElements}]`;
      }
    case 'IntArray':
      if (item.nbteditor_data_value.length === 0) {
        return "[IntArray empty]";
      } else if (item.nbteditor_data_value.length <= 10) {
        return `[IntArray ${item.nbteditor_data_value.join(', ')}]`;
      } else {
        const firstElements = item.nbteditor_data_value.slice(0, 5).join(', ');
        const lastElements = item.nbteditor_data_value.slice(-5).join(', ');
        return `[IntArray ${firstElements}, ... (${item.nbteditor_data_value.length - 10} more), ${lastElements}]`;
      }
    case 'LongArray':
      if (item.nbteditor_data_value.length === 0) {
        return "[LongArray empty]";
      } else if (item.nbteditor_data_value.length <= 8) {
        return `[LongArray ${item.nbteditor_data_value.join(', ')}]`;
      } else {
        const firstElements = item.nbteditor_data_value.slice(0, 3).join(', ');
        const lastElements = item.nbteditor_data_value.slice(-3).join(', ');
        return `[LongArray ${firstElements}, ... (${item.nbteditor_data_value.length - 6} more), ${lastElements}]`;
      }
    default:
      return JSON.stringify(item.nbteditor_data_value);
  }
}

// 获取类型的首字母
function getTypeInitial(type: string): string {
  if (type === 'String') {
    return 'T';
  }
  return type.charAt(0);
}

// 根据类型获取颜色
function getTypeColor(type: string): string {
  const colorMap: Record<string, string> = {
    'Byte': '#007bff',
    'Short': '#17a2b8',
    'Int': '#28a745',
    'Long': '#ffc107',
    'Float': '#fd7e14',
    'Double': '#dc3545',
    'String': '#6f42c1',
    'List': '#e83e8c',
    'Compound': '#20c997',
    'ByteArray': '#6c757d',
    'IntArray': '#343a40',
    'LongArray': '#495057'
  };

  return colorMap[type] || '#6c757d';
}
</script>


<template>
  <main class="container">
    <div class="header">
      <div class="row">
        <el-button class="open-btn" type="primary" @click="openFile">Select file...</el-button>
      </div>
    </div>

    <!-- 显示数据 -->
    <div v-if="nbtData && !loading" class="tree-container">
      <el-tree
          :key="treeData.length"
          :data="treeData"
          node-key="id"
          :props="{ children: 'children', label: 'label' }"
          :expand-on-click-node="true"
          class="tree-content"
          :render-after-expand="false"
          :lazy="false"
      >
        <template #default="{ data }">

          <div
              class="custom-tree-node"
              :title="data.id"
          >  <span
              class="node-type"
              :title="data.type"
              :style="{ backgroundColor: getTypeColor(data.type) }"
          >
              {{ getTypeInitial(data.type) }}
            </span>
            <span class="node-label" :style="{ color: getTypeColor(data.type) }">{{ data.label }}:</span>
            <span class="node-value">{{ data.displayValue }}</span>
          </div>
        </template>
      </el-tree>
    </div>
  </main>
</template>

<style scoped>

</style>
<style>
:root {
  font-family: Inter, Avenir, Helvetica, Arial, sans-serif;
  font-size: 16px;
  line-height: 24px;
  font-weight: 400;

  color: #0f0f0f;
  background-color: #f6f6f6;

  font-synthesis: none;
  text-rendering: optimizeLegibility;
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
  -webkit-text-size-adjust: 100%;
}

/* 专门针对macOS系统的字体设置 */
@supports (-webkit-appearance: none) {
  :root {
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  }
}

body {
  overflow: hidden;
}

.container {
  margin: 0;
  display: flex;
  flex-direction: column;
  text-align: center;
  overflow: hidden;
  height: 100vh;
}

.header {
  flex-shrink: 0; /* 防止头部被压缩 */
}

.row {
  display: flex;
  justify-content: center;
  flex-shrink: 0;
}

.open-btn {
  width: 100px;
}

a {
  font-weight: 500;
  color: #646cff;
  text-decoration: inherit;
}

a:hover {
  color: #535bf2;
}

h1 {
  text-align: center;
}


.tree-container {
  flex: 1; /* 占据剩余空间 */
  margin: 20px;
  text-align: left;
  display: flex;
  flex-direction: column;
  min-height: 0; /* 允许容器收缩 */
}

.tree-content {
  overflow: auto; /* 超出时滚动 */
  background: #f8f9fa;
  border: 1px solid #dee2e6;
  border-radius: 4px;
  padding: 15px;
}

.custom-tree-node {
  flex: 1;
  display: flex;
  align-items: center;
  font-size: 16px;
  /* 允许节点内容水平滚动 */
  overflow-x: auto;
  padding-right: 8px;
}

.node-type {
  font-size: 12px;
  width: 20px;
  height: 20px;
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 5px;
  margin-right: 10px;
  white-space: nowrap;
  font-weight: bold;
  color: #efefef;
  flex-shrink: 0;
}

.node-label {
  font-weight: bold;
  color: #007bff;
  margin-right: 10px;
}

.node-value {
  font-family: monospace;
  color: #28a745;
  flex: 1;
  overflow: hidden;
  text-overflow: ellipsis;
}
</style>