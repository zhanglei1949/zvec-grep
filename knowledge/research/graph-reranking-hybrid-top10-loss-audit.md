# Hybrid Top‑10 Gold 掉榜复盘

**首轮 5% 对照的掉榜全部发生在去重之前。** 58 次「请求 × 策略 × Gold」掉榜中，8 次在加图分后的纯分排序里已出前十，50 次体现为同文件逐位选榜时的竞争变化。50 次中有 10 次的 Gold 在两组纯分排序里都在前十外，只在无图逐位初选中进榜。

## 审计范围

从原实验 Hybrid 的实际 limit=10 请求筛选 Gold 掉榜。相同请求中记录的候选 ID、RRF 顺序、原分和 PPR 正增量全部复用。使用临时诊断版调用现有选榜器，逐次验证无图终榜和对应 PPR 终榜的实体及顺序与原记录完全一致。覆盖 20 道题、99 次请求、322 个有掉榜的请求配置、595 次 Gold 掉榜。同题五次重复、不同种子与上限分别计数。

表中「原分」指静态相关性纯排序，「加图分」指加上该档上限下实际 PPR 增量后按分直排，「同文件」指逐位选出的初选前十，「终榜」指嵌套去重并补位重排后的结果。如果两个 Gold 都由同一个结果覆盖，那个结果离榜会计为两次 Gold 掉榜。

| 上限 | 加图分阶段已掉出 | 同文件选榜阶段出现差异 | 去重阶段新增掉榜 | 合计 |
| --- | ---: | ---: | ---: | ---: |
| 2.5% | 8 | 30 | 0 | 38 |
| 5% | 8 | 50 | 0 | 58 |
| 10% | 8 | 80 | 0 | 88 |
| 不封顶 | 106 | 305 | 0 | 411 |

## 首轮 5% 逐题

| 题 | 种子 | 掉榜 Gold | 原分 → 加图分 → 同文件 → 终榜 | 无图终榜 | 原因与替代结果 |
| --- | --- | --- | --- | ---: | --- |
| matplotlib:37 | 全池 | Fonts.get_metrics、Fonts.render_glyph | 5 → 6 → 榜外 → 榜外 | 9 | 同文件的 TruetypeFonts._get_info 抢到第 9。 |
| matplotlib:37 | 前 5 / 精确优先 | Fonts.get_metrics、Fonts.render_glyph | 5 → 7 → 榜外 → 榜外 | 9 | 同文件的 TruetypeFonts 类抢到第 9。 |
| conan:19 | 全池 | Requirements.__call__、Requirements.tool_require | 榜外 → 榜外 → 榜外 → 榜外 | 10 | 无图在逐位初选第 10 选中 Requirements。加图分后，同文件的 Requirement 赢了这个位次。 |
| django:21 | 前 5 / 精确优先 | Operation | 10 → 榜外 → 榜外 → 榜外 | 9 | squashmigrations.py 的 Command.handle 在加分阶段超车，终榜第 7。 |
| Quarry 2473eb08 | 前 5 / 精确优先 | ResetForRetry | 3 → 3 → 榜外 → 榜外 | 10 | maybeQueueAck 抢到第 9；原第 9 的 packetPacker 顺延到第 10。 |

- **Matplotlib。** 第 1 名已经占了一个 _mathtext.py 名额。选第 9 名时，Fonts 的有效分是 0.60516，得到图加分的同文件竞争者分别是 0.61116（全池）和 0.64651（前 5）。竞争者被选中后，Fonts 再降一档到 0.45387，掉出前十。两个 Gold 原本都由 Fonts 这条结果覆盖。
- **Conan。** 两个类都在纯分前十外。真实选榜下一步选第 10 名时，这两个候选的同文件降权计数都为零。Requirements 的分数是 0.47088；Requirement 由 0.43571 加到 0.47687，拿下第 10。这个例子是图分改变了逐位初选的边界竞争。
- **Django。** Command.handle 从 0.71106 加到 0.76210，超过保持 0.71750 的 Operation。在五次重复中，四次发生掉榜，另外一次 PPR 超时后回到无图结果。
- **Quarry。** ResetForRetry 在两种纯分顺序中都排第 3。实际选榜时，已有一个 sent_packet_handler.go 结果，ResetForRetry 的有效分降到 0.57764。另一个文件的 maybeQueueAck 从 0.56752 加到 0.62454，先于 0.59767 的 packetPacker 进榜。packetPacker 占了第 10，ResetForRetry 留在榜外。

这四题的掉榜设置在去重补位后维持了各自的初选前十。精确优先在发生掉榜的这些请求上使用前 5 回退，两个设置的榜单一致。

## 其余设定逐题

以下列出每道题、每个设置开始失去 Gold 的阶段。竞争对手是基线初选名次对应的图组候选；若在纯分阶段已掉出，列出加分后进入纯分前十的边界对手。终榜新入是相对无图终榜出现的新实体，与同一 Gold 的位置竞争可以经过一次或多次顺延。

### Quarry 0baf16ea

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | runConnection | 同文件选榜 | 1 / 3 / 榜外 / 榜外 | 1 | NewQuicProxy（proxy.go:100） | NewQuicProxy（proxy.go:100）、QuicProxy.newConnection（proxy.go:167） | 5 |
| 前 5 / 不封顶 | runProxy | 同文件选榜 | 2 / 4 / 榜外 / 榜外 | 5 | sentPacketHandler（sent_packet_handler.go:48） | NewQuicProxy（proxy.go:100）、QuicProxy.newConnection（proxy.go:167） | 5 |
| 精确优先 / 不封顶 | runConnection | 同文件选榜 | 1 / 3 / 榜外 / 榜外 | 1 | NewQuicProxy（proxy.go:100） | NewQuicProxy（proxy.go:100）、QuicProxy.newConnection（proxy.go:167） | 5 |
| 精确优先 / 不封顶 | runProxy | 同文件选榜 | 2 / 4 / 榜外 / 榜外 | 5 | sentPacketHandler（sent_packet_handler.go:48） | NewQuicProxy（proxy.go:100）、QuicProxy.newConnection（proxy.go:167） | 5 |

### Quarry 0eec9aed

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | lookup_package | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 前 5 / 不封顶 | new | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 前 5 / 不封顶 | query_graphql | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 前 5 / 不封顶 | with_local_cache | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 精确优先 / 不封顶 | lookup_package | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 精确优先 / 不封顶 | new | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 精确优先 / 不封顶 | query_graphql | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |
| 精确优先 / 不封顶 | with_local_cache | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | utils.get_cross_compile_setup（create_exe.rs:1582） | WapmSource.query（wapm_source.rs:131）、utils.get_cross_compile_setup（create_exe.rs:1582）、http_fetch.download_release（create_exe.rs:2163）、utils.get_libwasmer_cache_path（create_exe.rs:1872）、decode_summary（wapm_source.rs:200） | 5 |

### Quarry 13749191

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 10% | getClient | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | RoundTripOpt（roundtrip.go:63） | DialContext（client.go:168） | 5 |
| 前 5 / 不封顶 | getClient | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | client.RoundTrip（client.go:209） | dialContext（client.go:179）、DialContext（client.go:168）、DialEarlyContext（client.go:155） | 5 |
| 精确优先 / 10% | getClient | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | RoundTripOpt（roundtrip.go:63） | DialContext（client.go:168） | 5 |
| 精确优先 / 不封顶 | getClient | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | client.RoundTrip（client.go:209） | dialContext（client.go:179）、DialContext（client.go:168）、DialEarlyContext（client.go:155） | 5 |

### Quarry 2473eb08

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 全池 / 不封顶 | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | packetPacker（packet_packer.go:133） | receivedPacketTracker.ReceivedPacket（received_packet_tracker.go:47） | 5 |
| 前 5 / 10% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | packetPacker（packet_packer.go:133） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 前 5 / 2.5% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 前 5 / 5% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | packetPacker（packet_packer.go:133） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 前 5 / 不封顶 | ResetForRetry | 加图分 | 3 / 榜外 / 榜外 / 榜外 | 10 | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | receivedPacketTracker.ReceivedPacket（received_packet_tracker.go:47）、newPacketNumberSpace（sent_packet_handler.go:35）、packetNumberGenerator.Pop（packet_number_generator.go:36）、sentPacketHistory.Iterate（sent_packet_history.go:35）、MaxPacketNumber（minmax.go:157）、sentPacketHandler.SentPacket（sent_packet_handler.go:125）、sentPacketHandler.getPacketNumberSpace（sent_packet_handler.go:132）、receivedPacketHistory.ReceivedPacket（received_packet_history.go:25） | 5 |
| 精确优先 / 10% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | packetPacker（packet_packer.go:133） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 精确优先 / 2.5% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 精确优先 / 5% | ResetForRetry | 同文件选榜 | 3 / 3 / 榜外 / 榜外 | 10 | packetPacker（packet_packer.go:133） | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | 5 |
| 精确优先 / 不封顶 | ResetForRetry | 加图分 | 3 / 榜外 / 榜外 / 榜外 | 10 | receivedPacketTracker.maybeQueueAck（received_packet_tracker.go:94） | receivedPacketTracker.ReceivedPacket（received_packet_tracker.go:47）、newPacketNumberSpace（sent_packet_handler.go:35）、packetNumberGenerator.Pop（packet_number_generator.go:36）、sentPacketHistory.Iterate（sent_packet_history.go:35）、MaxPacketNumber（minmax.go:157）、sentPacketHandler.SentPacket（sent_packet_handler.go:125）、sentPacketHandler.getPacketNumberSpace（sent_packet_handler.go:132）、receivedPacketHistory.ReceivedPacket（received_packet_history.go:25） | 5 |

### Quarry 7676e455

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | Fuzz | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 5 | Header.PacketType（header.go:236） | parseHeader（header.go:94）、session.handlePacketImpl（session.go:812）、packetUnpacker.unpackShortHeaderPacket（packet_unpacker.go:139）、packetUnpacker.unpackLongHeaderPacket（packet_unpacker.go:119）、session.tryQueueingUndecryptablePacket（session.go:1822）、parseHeaderImpl（header.go:104）、packetUnpacker.unpackHeader（packet_unpacker.go:165） | 5 |

### Quarry 80bb8532

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | CheckCache | 加图分 | 1 / 榜外 / 榜外 / 榜外 | 1 | intraQueryCache.CheckCache（http.go:1025） | insertIntoHTTPSendInterQueryCache（http.go:583）、getHTTPSendCache（http.go:482）、checkHTTPSendCache（http.go:499）、revalidateCachedResponse（http.go:699）、intraQueryCache.InsertIntoCache（http.go:1030）、newForceCacheParams（http.go:1072）、Cache.Get（builtins.go:26） | 5 |
| 精确优先 / 不封顶 | CheckCache | 加图分 | 1 / 榜外 / 榜外 / 榜外 | 1 | intraQueryCache.CheckCache（http.go:1025） | insertIntoHTTPSendInterQueryCache（http.go:583）、getHTTPSendCache（http.go:482）、checkHTTPSendCache（http.go:499）、revalidateCachedResponse（http.go:699）、intraQueryCache.InsertIntoCache（http.go:1030）、newForceCacheParams（http.go:1072）、Cache.Get（builtins.go:26） | 5 |

### Quarry 82beaf67

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | create_literal_schema | 同文件选榜 | 1 / 4 / 榜外 / 榜外 | 1 | create_schema（schema.py:856） | create_schema（schema.py:856）、parse_schema（schema_parsing.py:134）、create_schema_for_annotation（schema.py:324）、is_schema_value（schema_parsing.py:62） | 5 |
| 精确优先 / 不封顶 | create_literal_schema | 同文件选榜 | 1 / 4 / 榜外 / 榜外 | 1 | create_schema（schema.py:856） | create_schema（schema.py:856）、parse_schema（schema_parsing.py:134）、create_schema_for_annotation（schema.py:324）、is_schema_value（schema_parsing.py:62） | 5 |

### Quarry aa0c13f6

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | createSuspenseBoundary | 加图分 | 2 / 榜外 / 榜外 / 榜外 | 2 | needTransition（renderer.ts:2426） | mountSuspense（Suspense.ts:128）、flushPreFlushCbs（scheduler.ts:141）、SuspenseBoundary.resolve（Suspense.ts:401）、createHydrationFunctions（hydration.ts:75）、updateSlots（componentSlots.ts:190）、needTransition（renderer.ts:2426）、createComponentInstance（component.ts:524） | 5 |
| 精确优先 / 不封顶 | createSuspenseBoundary | 加图分 | 2 / 榜外 / 榜外 / 榜外 | 2 | needTransition（renderer.ts:2426） | mountSuspense（Suspense.ts:128）、flushPreFlushCbs（scheduler.ts:141）、SuspenseBoundary.resolve（Suspense.ts:401）、createHydrationFunctions（hydration.ts:75）、updateSlots（componentSlots.ts:190）、needTransition（renderer.ts:2426）、createComponentInstance（component.ts:524） | 5 |

### Quarry c14e99c8

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 10% | visit_identifier_mut | 同文件选榜 | 3 / 4 / 榜外 / 榜外 | 9 | FunctionExpression（ordinary_function.rs:179） | BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525） | 5 |
| 前 5 / 10% | visit_with_mut | 同文件选榜 | 3 / 4 / 榜外 / 榜外 | 9 | FunctionExpression（ordinary_function.rs:179） | BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525） | 5 |
| 前 5 / 不封顶 | escape_all_bindings | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 4 | FunctionScopes.parameter_scope（scope.rs:647） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 前 5 / 不封顶 | function_declaration_instantiation | 同文件选榜 | 1 / 7 / 榜外 / 榜外 | 1 | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 前 5 / 不封顶 | visit_identifier_mut | 同文件选榜 | 3 / 9 / 榜外 / 榜外 | 9 | MappedArguments（arguments.rs:145） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 前 5 / 不封顶 | visit_with_mut | 同文件选榜 | 3 / 9 / 榜外 / 榜外 | 9 | MappedArguments（arguments.rs:145） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 精确优先 / 10% | visit_identifier_mut | 同文件选榜 | 3 / 4 / 榜外 / 榜外 | 9 | FunctionExpression（ordinary_function.rs:179） | BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525） | 5 |
| 精确优先 / 10% | visit_with_mut | 同文件选榜 | 3 / 4 / 榜外 / 榜外 | 9 | FunctionExpression（ordinary_function.rs:179） | BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525） | 5 |
| 精确优先 / 不封顶 | escape_all_bindings | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 4 | FunctionScopes.parameter_scope（scope.rs:647） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 精确优先 / 不封顶 | function_declaration_instantiation | 同文件选榜 | 1 / 7 / 榜外 / 榜外 | 1 | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 精确优先 / 不封顶 | visit_identifier_mut | 同文件选榜 | 3 / 9 / 榜外 / 榜外 | 9 | MappedArguments（arguments.rs:145） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |
| 精确优先 / 不封顶 | visit_with_mut | 同文件选榜 | 3 / 9 / 榜外 / 榜外 | 9 | MappedArguments（arguments.rs:145） | BindingCollectorVisitor<'_>.visit_function_like（scope_analyzer.rs:1133）、CallEvalSpread.operation（mod.rs:119）、CallEval.operation（mod.rs:18）、FunctionScopes.parameter_scope（scope.rs:647）、BindingEscapeAnalyzer<'_>.visit_function_like（scope_analyzer.rs:525）、FunctionScopes.body_scope（scope.rs:655） | 5 |

### Quarry e57caf0b

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | handlePacketImpl | 加图分 | 2 / 榜外 / 榜外 / 榜外 | 2 | connIDManager.ChangeInitialConnID（conn_id_manager.go:161） | ListenAndServe（server.go:375）、baseServer.run（server.go:193）、session.handleSinglePacket（session.go:733）、packetHandlerMap.listen（packet_handler_map.go:217）、baseServer.sendVersionNegotiationPacket（server.go:557）、ConnectionID.Equal（connection_id.go:50）、connIDManager.ChangeInitialConnID（conn_id_manager.go:161）、baseServer.handleInitialImpl（server.go:346）、packetHandlerMap.maybeHandleStatelessReset（packet_handler_map.go:275）、Server.SetQuicHeaders（server.go:336） | 5 |
| 精确优先 / 不封顶 | handlePacketImpl | 加图分 | 2 / 榜外 / 榜外 / 榜外 | 2 | connIDManager.ChangeInitialConnID（conn_id_manager.go:161） | ListenAndServe（server.go:375）、baseServer.run（server.go:193）、session.handleSinglePacket（session.go:733）、packetHandlerMap.listen（packet_handler_map.go:217）、baseServer.sendVersionNegotiationPacket（server.go:557）、ConnectionID.Equal（connection_id.go:50）、connIDManager.ChangeInitialConnID（conn_id_manager.go:161）、baseServer.handleInitialImpl（server.go:346）、packetHandlerMap.maybeHandleStatelessReset（packet_handler_map.go:275）、Server.SetQuicHeaders（server.go:336） | 5 |

### conan:19

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 全池 / 10% | Requirements.__call__ | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | DepsGraphBuilder（graph_builder.py:21） | Requirement（requires.py:7） | 5 |
| 全池 / 10% | Requirements.tool_require | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | DepsGraphBuilder（graph_builder.py:21） | Requirement（requires.py:7） | 5 |
| 全池 / 5% | Requirements.__call__ | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | Requirement（requires.py:7） | Requirement（requires.py:7） | 5 |
| 全池 / 5% | Requirements.tool_require | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | Requirement（requires.py:7） | Requirement（requires.py:7） | 5 |
| 全池 / 不封顶 | Requirements.__call__ | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | DepsGraphBuilder（graph_builder.py:21） | Requirement（requires.py:7） | 5 |
| 全池 / 不封顶 | Requirements.tool_require | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 10 | DepsGraphBuilder（graph_builder.py:21） | Requirement（requires.py:7） | 5 |

### conan:27

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | Git.__init__ | 同文件选榜 | 1 / 10 / 榜外 / 榜外 | 1 | Git.run（git.py:39） | Git.run（git.py:39）、Git.commit_in_remote（git.py:98）、test_multi_folder_repo（test_git_get_commit.py:41）、Git.coordinates_to_conandata（git.py:273）、test_relative_folder_repo（test_git_get_commit.py:109）、Git.get_remote_url（git.py:72）、test_submodule_repo（test_git_get_commit.py:175） | 5 |
| 前 5 / 不封顶 | Git.is_dirty | 同文件选榜 | 1 / 10 / 榜外 / 榜外 | 1 | Git.run（git.py:39） | Git.run（git.py:39）、Git.commit_in_remote（git.py:98）、test_multi_folder_repo（test_git_get_commit.py:41）、Git.coordinates_to_conandata（git.py:273）、test_relative_folder_repo（test_git_get_commit.py:109）、Git.get_remote_url（git.py:72）、test_submodule_repo（test_git_get_commit.py:175） | 5 |
| 精确优先 / 不封顶 | Git.__init__ | 同文件选榜 | 1 / 10 / 榜外 / 榜外 | 1 | Git.run（git.py:39） | Git.run（git.py:39）、Git.commit_in_remote（git.py:98）、test_multi_folder_repo（test_git_get_commit.py:41）、Git.coordinates_to_conandata（git.py:273）、test_relative_folder_repo（test_git_get_commit.py:109）、Git.get_remote_url（git.py:72）、test_submodule_repo（test_git_get_commit.py:175） | 5 |
| 精确优先 / 不封顶 | Git.is_dirty | 同文件选榜 | 1 / 10 / 榜外 / 榜外 | 1 | Git.run（git.py:39） | Git.run（git.py:39）、Git.commit_in_remote（git.py:98）、test_multi_folder_repo（test_git_get_commit.py:41）、Git.coordinates_to_conandata（git.py:273）、test_relative_folder_repo（test_git_get_commit.py:109）、Git.get_remote_url（git.py:72）、test_submodule_repo（test_git_get_commit.py:175） | 5 |

### conan:39

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | TestMultiRemotes.test_conan_install_update | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 8 | RemotesAPI（remotes.py:21） | UploadAPI::upload_full._upload_pkglist（upload.py:113）、ConanProxy._find_newest_recipe_in_remotes（proxy.py:99）、Git.commit_in_remote（git.py:98）、upload（upload.py:41）、ConanProxy._download_recipe（proxy.py:148）、Git.get_remote_url（git.py:72）、ConanProxy._download（proxy.py:162） | 5 |
| 精确优先 / 不封顶 | TestMultiRemotes.test_conan_install_update | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 8 | RemotesAPI（remotes.py:21） | UploadAPI::upload_full._upload_pkglist（upload.py:113）、ConanProxy._find_newest_recipe_in_remotes（proxy.py:99）、Git.commit_in_remote（git.py:98）、upload（upload.py:41）、ConanProxy._download_recipe（proxy.py:148）、Git.get_remote_url（git.py:72）、ConanProxy._download（proxy.py:162） | 5 |

### django:21

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 10% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（migrate.py:96） | Command.handle（squashmigrations.py:61） | 4 |
| 前 5 / 2.5% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（migrate.py:96） | Command.handle（squashmigrations.py:61） | 4 |
| 前 5 / 5% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（squashmigrations.py:61） | Command.handle（squashmigrations.py:61） | 4 |
| 前 5 / 不封顶 | IrreversibleError | 加图分 | 9 / 榜外 / 榜外 / 榜外 | 8 | Command.write_to_last_migration_files（makemigrations.py:264） | MigrationWriter.as_string（writer.py:129）、Command.handle（makemigrations.py:105）、Command.handle（squashmigrations.py:61）、WriterTests.test_custom_operation（test_writer.py:1061） | 4 |
| 前 5 / 不封顶 | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.write_to_last_migration_files（makemigrations.py:264） | MigrationWriter.as_string（writer.py:129）、Command.handle（makemigrations.py:105）、Command.handle（squashmigrations.py:61）、WriterTests.test_custom_operation（test_writer.py:1061） | 4 |
| 精确优先 / 10% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（migrate.py:96） | Command.handle（squashmigrations.py:61） | 4 |
| 精确优先 / 2.5% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（migrate.py:96） | Command.handle（squashmigrations.py:61） | 4 |
| 精确优先 / 5% | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.handle（squashmigrations.py:61） | Command.handle（squashmigrations.py:61） | 4 |
| 精确优先 / 不封顶 | IrreversibleError | 加图分 | 9 / 榜外 / 榜外 / 榜外 | 8 | Command.write_to_last_migration_files（makemigrations.py:264） | MigrationWriter.as_string（writer.py:129）、Command.handle（makemigrations.py:105）、Command.handle（squashmigrations.py:61）、WriterTests.test_custom_operation（test_writer.py:1061） | 4 |
| 精确优先 / 不封顶 | Operation | 加图分 | 10 / 榜外 / 榜外 / 榜外 | 9 | Command.write_to_last_migration_files（makemigrations.py:264） | MigrationWriter.as_string（writer.py:129）、Command.handle（makemigrations.py:105）、Command.handle（squashmigrations.py:61）、WriterTests.test_custom_operation（test_writer.py:1061） | 4 |

### matplotlib:37

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 全池 / 10% | Fonts.get_metrics | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts._get_info（_mathtext.py:373） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 全池 / 10% | Fonts.render_glyph | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts._get_info（_mathtext.py:373） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 全池 / 5% | Fonts.get_metrics | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts._get_info（_mathtext.py:373） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 全池 / 5% | Fonts.render_glyph | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts._get_info（_mathtext.py:373） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 全池 / 不封顶 | Fonts.get_metrics | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 全池 / 不封顶 | Fonts.render_glyph | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts._get_info（_mathtext.py:373） | 5 |
| 前 5 / 10% | Fonts.get_metrics | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 10% | Fonts.render_glyph | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 2.5% | Fonts.get_metrics | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 2.5% | Fonts.render_glyph | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 5% | Fonts.get_metrics | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 5% | Fonts.render_glyph | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 前 5 / 不封顶 | Fonts.get_metrics | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 9 | TruetypeFonts._get_glyph（_mathtext.py:368） | TruetypeFonts（_mathtext.py:329）、Dvi._put_char_real（dviread.py:400）、FontMetrics（_mathtext.py:179）、DviFont（dviread.py:559） | 5 |
| 前 5 / 不封顶 | Fonts.render_glyph | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 9 | TruetypeFonts._get_glyph（_mathtext.py:368） | TruetypeFonts（_mathtext.py:329）、Dvi._put_char_real（dviread.py:400）、FontMetrics（_mathtext.py:179）、DviFont（dviread.py:559） | 5 |
| 精确优先 / 10% | Fonts.get_metrics | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 10% | Fonts.render_glyph | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | RendererPS.draw_text（backend_ps.py:761） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 2.5% | Fonts.get_metrics | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 2.5% | Fonts.render_glyph | 同文件选榜 | 5 / 6 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 5% | Fonts.get_metrics | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 5% | Fonts.render_glyph | 同文件选榜 | 5 / 7 / 榜外 / 榜外 | 9 | TruetypeFonts（_mathtext.py:329） | TruetypeFonts（_mathtext.py:329） | 5 |
| 精确优先 / 不封顶 | Fonts.get_metrics | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 9 | TruetypeFonts._get_glyph（_mathtext.py:368） | TruetypeFonts（_mathtext.py:329）、Dvi._put_char_real（dviread.py:400）、FontMetrics（_mathtext.py:179）、DviFont（dviread.py:559） | 5 |
| 精确优先 / 不封顶 | Fonts.render_glyph | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 9 | TruetypeFonts._get_glyph（_mathtext.py:368） | TruetypeFonts（_mathtext.py:329）、Dvi._put_char_real（dviread.py:400）、FontMetrics（_mathtext.py:179）、DviFont（dviread.py:559） | 5 |

### pylint:9

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | VariablesChecker._defined_in_function_definition | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 前 5 / 不封顶 | VariablesChecker._ignore_class_scope | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 前 5 / 不封顶 | VariablesChecker._is_variable_violation | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 前 5 / 不封顶 | VariablesChecker._should_node_be_skipped | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 精确优先 / 不封顶 | VariablesChecker._defined_in_function_definition | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 精确优先 / 不封顶 | VariablesChecker._ignore_class_scope | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 精确优先 / 不封顶 | VariablesChecker._is_variable_violation | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |
| 精确优先 / 不封顶 | VariablesChecker._should_node_be_skipped | 同文件选榜 | 2 / 10 / 榜外 / 榜外 | 2 | _is_attribute_property（class_checker.py:448） | PrivateImportChecker._populate_type_annotations_function（private_import.py:173）、_is_attribute_property（class_checker.py:448）、PrivateImportChecker._populate_type_annotations（private_import.py:134）、VariablesChecker.visit_const（variables.py:3457）、ClassChecker._is_class_or_instance_attribute（class_checker.py:2031）、VariablesChecker._store_type_annotation_names（variables.py:3019）、VariablesChecker.leave_functiondef（variables.py:1531）、PrivateImportChecker._get_type_annotation_names（private_import.py:114） | 5 |

### reflex:6

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | ComputedVar.__get__ | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 前 5 / 不封顶 | ComputedVar._deps | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 前 5 / 不封顶 | ComputedVar.fget | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 前 5 / 不封顶 | ComputedVar.mark_dirty | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 前 5 / 不封顶 | DependencyTracker.load_attr_or_method | 同文件选榜 | 3 / 8 / 榜外 / 榜外 | 3 | computed_var（base.py:2741） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 精确优先 / 不封顶 | ComputedVar.__get__ | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 精确优先 / 不封顶 | ComputedVar._deps | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 精确优先 / 不封顶 | ComputedVar.fget | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 精确优先 / 不封顶 | ComputedVar.mark_dirty | 同文件选榜 | 2 / 7 / 榜外 / 榜外 | 2 | computed_var.wrapper（base.py:2799） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |
| 精确优先 / 不封顶 | DependencyTracker.load_attr_or_method | 同文件选榜 | 3 / 8 / 榜外 / 榜外 | 3 | computed_var（base.py:2741） | DependencyTracker._populate_dependencies（dep_tracking.py:296）、computed_var（base.py:2741）、DynamicRouteVar（base.py:2534）、DependencyTracker.handle_getting_var（dep_tracking.py:268） | 5 |

### requests:16

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | merge_cookies | 加图分 | 4 / 榜外 / 榜外 / 榜外 | 9 | morsel_to_cookie（cookies.py:492） | RequestsCookieJar.copy（cookies.py:428）、create_cookie（cookies.py:455）、RequestsCookieJar.set_cookie（cookies.py:349）、RequestsCookieJar.set（cookies.py:206） | 5 |
| 精确优先 / 不封顶 | PreparedRequest.prepare_cookies | 加图分 | 5 / 榜外 / 榜外 / 榜外 | 3 | RequestsCookieJar.set（cookies.py:206） | RequestsCookieJar.set_cookie（cookies.py:349）、PreparedRequest.copy（models.py:382）、create_cookie（cookies.py:455）、PreparedRequest.prepare（models.py:351）、RequestsCookieJar.copy（cookies.py:428） | 5 |
| 精确优先 / 不封顶 | merge_cookies | 加图分 | 4 / 榜外 / 榜外 / 榜外 | 9 | RequestsCookieJar.set（cookies.py:206） | RequestsCookieJar.set_cookie（cookies.py:349）、PreparedRequest.copy（models.py:382）、create_cookie（cookies.py:455）、PreparedRequest.prepare（models.py:351）、RequestsCookieJar.copy（cookies.py:428） | 5 |

### sympy:38

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | MatrixDeterminant.minor | 加图分 | 8 / 榜外 / 榜外 / 榜外 | 6 | _det_DOM（determinant.py:583） | __det_laplace（determinant.py:887）、det（determinant.py:56）、MatrixDeterminant._eval_determinant（matrices.py:66）、MatrixBase._eval_determinant（matrixbase.py:3335）、_det_DOM（determinant.py:583） | 5 |
| 前 5 / 不封顶 | _minor | 同文件选榜 | 4 / 9 / 榜外 / 榜外 | 9 | DFM.det（_dfm.py:524） | __det_laplace（determinant.py:887）、det（determinant.py:56）、MatrixDeterminant._eval_determinant（matrices.py:66）、MatrixBase._eval_determinant（matrixbase.py:3335）、_det_DOM（determinant.py:583） | 5 |
| 精确优先 / 不封顶 | MatrixDeterminant.minor | 加图分 | 8 / 榜外 / 榜外 / 榜外 | 6 | _det_DOM（determinant.py:583） | __det_laplace（determinant.py:887）、det（determinant.py:56）、MatrixDeterminant._eval_determinant（matrices.py:66）、MatrixBase._eval_determinant（matrixbase.py:3335）、_det_DOM（determinant.py:583） | 5 |
| 精确优先 / 不封顶 | _minor | 同文件选榜 | 4 / 9 / 榜外 / 榜外 | 9 | DFM.det（_dfm.py:524） | __det_laplace（determinant.py:887）、det（determinant.py:56）、MatrixDeterminant._eval_determinant（matrices.py:66）、MatrixBase._eval_determinant（matrixbase.py:3335）、_det_DOM（determinant.py:583） | 5 |

### xarray:32

| 设置 | Gold | 掉榜阶段 | 原分/图分/同文件/终榜 | 无图终榜 | 边界对手 | 终榜新增实体 | 次数 |
| --- | --- | --- | --- | ---: | --- | --- | ---: |
| 前 5 / 不封顶 | Coordinates.from_xindex | 同文件选榜 | 1 / 8 / 榜外 / 榜外 | 1 | TestCoordinates.test_from_xindex_error（test_coordinates.py:89） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |
| 前 5 / 不封顶 | Coordinates.update | 同文件选榜 | 3 / 10 / 榜外 / 榜外 | 1 | Variable（variable.py:347） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |
| 前 5 / 不封顶 | DataWithCoords.assign_coords | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 9 | NDPointIndex（nd_point_index.py:101） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |
| 精确优先 / 不封顶 | Coordinates.from_xindex | 同文件选榜 | 1 / 8 / 榜外 / 榜外 | 1 | TestCoordinates.test_from_xindex_error（test_coordinates.py:89） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |
| 精确优先 / 不封顶 | Coordinates.update | 同文件选榜 | 3 / 10 / 榜外 / 榜外 | 1 | Variable（variable.py:347） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |
| 精确优先 / 不封顶 | DataWithCoords.assign_coords | 同文件选榜 | 榜外 / 榜外 / 榜外 / 榜外 | 9 | NDPointIndex（nd_point_index.py:101） | TestCoordinates.test_from_xindex_error（test_coordinates.py:89）、Coordinates._construct_direct（coordinates.py:344）、Index.create_variables（indexes.py:168）、DataTreeCoordinates（coordinates.py:829）、coordinates_from_variable（coordinates.py:1200） | 5 |

## 证据

[逐题四阶段 Top‑10 完整榜单](/path/to/local-artifacts/zg-ppr-BzVRY5/hybrid-selector-audit/rankings-by-stage.md) · [逐 Gold 归因、分数和原始请求对照](/path/to/local-artifacts/zg-ppr-BzVRY5/hybrid-selector-audit/attribution.json) · [诊断运行脚本](/path/to/local-artifacts/zg-ppr-BzVRY5/hybrid-selector-audit/run.mjs)
