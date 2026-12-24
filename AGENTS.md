## 项目约束

实验阶段原型, 只求跑通:

- 最少代码: 不加没人要的抽象、配置、兼容层.
- 可恢复错误用 `Result` 传播, 需要区分处理时用 `thiserror`, 应用层用 `anyhow` 补充上下文, 在调用边界反馈.
- 不写、不保留、不运行任何测试.
- 不写代码注释.
- 所有界面图标必须使用 Lucide, 统一通过 `lucide!` 引用, 不用 CPUI 内置图标.
- `winc` 是唯一最佳实践来源: 代码与结构都必须对照 winc 已有实现, 不另造一套.

<!-- clonedeps head -->
## Cloned Dependency Source

Read-only dependency source repositories are available under `.agents/clonedeps/repos/` for inspection. Do not edit these clones. Keep this list in sync with `.agents/clonedeps/lock.json`: when a dependency is added, removed or upgraded, update the lock file and run `sync`.

| Dependency | Version | Path |
| --- | --- | --- |
| `anyhow` | `1.0.105` | `.agents/clonedeps/repos/anyhow__c89c` |
| `base64` | `0.23.1` | `.agents/clonedeps/repos/base64__069b` |
| `cpui` | `0.4.3` | `.agents/clonedeps/repos/cpui__1ae4` |
| `cpui-desktop` | `0.4.3` | `.agents/clonedeps/repos/cpui-desktop__1ae4` |
| `cpui-notify` | `0.4.3` | `.agents/clonedeps/repos/cpui-notify__1ae4` |
| `dirs` | `7.0.0` | `.agents/clonedeps/repos/dirs__793c` |
| `easytier` | `2.7.2` | `.agents/clonedeps/repos/easytier__2d5d` |
| `easytier-core` | `2.7.2` | `.agents/clonedeps/repos/easytier-core__2d5d` |
| `thiserror` | `2.0.21` | `.agents/clonedeps/repos/thiserror__b182` |
| `winc` | `0.3.601` | `.agents/clonedeps/repos/winc__9c1c` |
| `windows` | `0.101.0` | `.agents/clonedeps/repos/windows__ac9f` |

<!-- clonedeps tail -->
