"use client";

import React, { useState } from "react";
import {
  KineticCounter,
  MOTION_PROMPT_SPECS,
  MaskReveal,
  OreAccordion,
  OreButton,
  OreCalloutBanner,
  OreCard,
  OreCheckbox,
  OreDialog,
  OreDrawer,
  OreInput,
  OreKeycap,
  OreProgressBar,
  OreRadioGroup,
  OreSkeleton,
  OreSlider,
  OreSpinner,
  OreSwitch,
  OreTabs,
  OreTag,
  StaggerItem,
} from "@ore-ui";

export default function UiGalleryPage() {
  const [tab, setTab] = useState("core");
  const [seg, setSeg] = useState("friends");
  const [sw1, setSw1] = useState(true);
  const [sw2, setSw2] = useState(false);
  const [chk1, setChk1] = useState(true);
  const [chk2, setChk2] = useState(false);
  const [radio, setRadio] = useState("fabric");
  const [radioRealms, setRadioRealms] = useState("plus");
  const [sliderMem, setSliderMem] = useState(6);
  const [sliderScale, setSliderScale] = useState(70);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [inputErr, setInputErr] = useState("");
  const [replayKey, setReplayKey] = useState(0);

  return (
    <div className="max-w-6xl mx-auto px-4 sm:px-6 py-10 space-y-8">
      <MaskReveal immediate>
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div className="space-y-2">
            <div className="flex flex-wrap gap-2">
              <OreTag tone="primary">@piportal/ore-ui-web</OreTag>
              <OreTag tone="info">1:1 Bedrock 1.27 Spec</OreTag>
              <OreTag tone="realms">Motion-Prompt Choreography</OreTag>
            </div>
            <h1 className="text-3xl font-bold text-white">
              Web 版 OreUI 1:1 规范展厅 & Motion-Prompt 动效库
            </h1>
            <p className="text-sm text-[#d0d1d4] max-w-3xl">
              外层 2px 黑框完整包裹按钮面与 4px 底部 3D 唇边（零双黑线割裂）、底对齐带 I/O 像素符且顶部凸起 4px 的开关、共享黑缝的下沉式 Bedrock Tabs 与 45° 菱形宝石单选框。
            </p>
          </div>
          <OreButton variant="gold" onClick={() => setReplayKey((k) => k + 1)}>
            重播入场动效
          </OreButton>
        </div>
      </MaskReveal>

      <OreTabs
        variant="bedrock"
        activeId={tab}
        onChange={setTab}
        items={[
          { id: "core", label: "核心交互控件 (1:1 Spec)" },
          { id: "motion", label: "Motion-Prompt 编排" },
          { id: "overlays", label: "浮层、表单与状态反馈" },
        ]}
      />

      {tab === "core" && (
        <div className="space-y-6">
          {/* Row 1: Buttons & SegmentedControl */}
          <div className="grid grid-cols-1 lg:grid-cols-12 gap-6">
            <OreCard
              surface="panel"
              header={
                <>
                  <span>3D 斜面按钮全变体（外框全包 4px 唇边 + 50ms 内部下沉）</span>
                  <OreTag tone="primary">BUTTON</OreTag>
                </>
              }
              className="lg:col-span-7"
            >
              <div className="grid grid-cols-2 sm:grid-cols-5 gap-3">
                <OreButton variant="primary" fullWidth>Primary</OreButton>
                <OreButton variant="secondary" fullWidth>Secondary</OreButton>
                <OreButton variant="neutral" fullWidth>Neutral</OreButton>
                <OreButton variant="destructive" fullWidth>Destructive</OreButton>
                <OreButton variant="realms" fullWidth>Realms</OreButton>
                <OreButton variant="gold" fullWidth>Gold</OreButton>
                <OreButton variant="legends" fullWidth>Legends</OreButton>
                <OreButton variant="dungeons" fullWidth>Dungeons</OreButton>
                <OreButton variant="ghost" fullWidth>Ghost</OreButton>
                <OreButton disabled fullWidth>Disabled</OreButton>
              </div>
            </OreCard>

            <OreCard
              surface="panel"
              header={
                <>
                  <span>Bedrock SegmentedControl（灰抬起 / 绿下沉 + 白底线）</span>
                  <OreTag tone="info">SEGMENTED</OreTag>
                </>
              }
              className="lg:col-span-5"
            >
              <div className="space-y-4">
                <OreTabs
                  variant="segmented"
                  activeId={seg}
                  onChange={setSeg}
                  items={[
                    { id: "invite", label: "仅受邀" },
                    { id: "friends", label: "仅好友" },
                    { id: "public", label: "公开联机" },
                  ]}
                />
                <div className="flex flex-wrap items-center gap-2 pt-1">
                  <OreKeycap>A</OreKeycap>
                  <OreKeycap>B</OreKeycap>
                  <OreKeycap>LB</OreKeycap>
                  <OreKeycap>RB</OreKeycap>
                  <span className="text-xs text-[#d0d1d4] ml-1">OreUI 像素键帽提示</span>
                </div>
              </div>
            </OreCard>
          </div>

          {/* Row 2: Switch, Checkbox, Diamond Radio, Sliders */}
          <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
            <OreCard
              surface="panel"
              header={
                <>
                  <span>底对齐 3D Switch（带 I/O）</span>
                  <OreTag tone="primary">250ms STEP</OreTag>
                </>
              }
            >
              <div className="space-y-4">
                <OreSwitch
                  checked={sw1}
                  onChange={setSw1}
                  label="启用硬件调查提示"
                  description="滑块高 30px 顶凸 4px，带 5 帧挤压回弹"
                />
                <OreSwitch
                  checked={sw2}
                  onChange={setSw2}
                  label="客户端实时 SSE 推送"
                  description="OFF 态灰色轨道 #8C8D90 + O 符号"
                />
              </div>
            </OreCard>

            <OreCard
              surface="panel"
              header={
                <>
                  <span>像素 Checkbox & 45° 菱形单选</span>
                  <OreTag tone="realms">◆ DIAMOND</OreTag>
                </>
              }
            >
              <div className="space-y-4">
                <div className="flex flex-wrap gap-4">
                  <OreCheckbox checked={chk1} onChange={setChk1} label="启动前校验 SHA-1" />
                  <OreCheckbox checked={chk2} onChange={setChk2} label="开启高对比度" />
                </div>
                <div className="pt-2 border-t-2 border-[#313233] space-y-3">
                  <OreRadioGroup
                    value={radio}
                    onChange={setRadio}
                    tone="green"
                    options={[
                      { value: "vanilla", label: "Vanilla" },
                      { value: "fabric", label: "Fabric" },
                      { value: "neoforge", label: "NeoForge" },
                    ]}
                  />
                  <OreRadioGroup
                    value={radioRealms}
                    onChange={setRadioRealms}
                    tone="purple"
                    options={[
                      { value: "plus", label: "Realms 紫调 A" },
                      { value: "std", label: "Realms 紫调 B" },
                    ]}
                  />
                </div>
              </div>
            </OreCard>

            <OreCard
              surface="panel"
              header={
                <>
                  <span>连续绿 / 10 段金 3D Slider</span>
                  <OreTag tone="notice">SLIDER</OreTag>
                </>
              }
            >
              <div className="space-y-5">
                <OreSlider
                  label="JVM 最大内存分配"
                  min={2}
                  max={16}
                  step={1}
                  value={sliderMem}
                  onChange={setSliderMem}
                  valueSuffix=" GB"
                />
                <OreSlider
                  label="Steam Deck UI 缩放 (Segmented)"
                  min={0}
                  max={100}
                  step={10}
                  segmented
                  value={sliderScale}
                  onChange={setSliderScale}
                  valueSuffix="%"
                />
              </div>
            </OreCard>
          </div>

          {/* Row 3: Recessed TextField & Tags */}
          <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
            <OreCard
              surface="panel"
              header={<span>4px 顶部凹陷 TextField + 200ms 校验抖动</span>}
            >
              <div className="space-y-3">
                <div className="flex items-start gap-3">
                  <div className="flex-1 min-w-0">
                    <OreInput
                      label="实例名称校验测试"
                      placeholder="点击右侧按钮测试错误态与 200ms 抖动"
                      error={inputErr}
                    />
                  </div>
                  <div className="pt-7 shrink-0">
                    <OreButton
                      variant="destructive"
                      size="sm"
                      onClick={() =>
                        setInputErr(inputErr ? "" : "名称包含非法字符（触发 200ms 抖动）")
                      }
                    >
                      切换错误
                    </OreButton>
                  </div>
                </div>
              </div>
            </OreCard>

            <OreCard
              surface="panel"
              header={<span>无边框紧凑 Bedrock Tint Tags & 进度条</span>}
            >
              <div className="space-y-4">
                <div className="flex flex-wrap gap-2">
                  <OreTag tone="primary">Primary</OreTag>
                  <OreTag tone="info">Informative</OreTag>
                  <OreTag tone="notice">Notice</OreTag>
                  <OreTag tone="neutral">Neutral</OreTag>
                  <OreTag tone="realms">Realms</OreTag>
                  <OreTag tone="danger">Danger</OreTag>
                </div>
                <OreProgressBar label="资源完整性校验进度" percent={76.5} tone="primary" />
              </div>
            </OreCard>
          </div>
        </div>
      )}

      {tab === "motion" && (
        <div key={replayKey} className="space-y-6">
          <MaskReveal immediate variant="wipe-right">
            <OreCalloutBanner tone="info" title="Motion-Prompt 规范参数映射">
              所有入场动效均严格遵循指数减速与弹簧物理曲线，并自动响应 prefers-reduced-motion 无障碍降级。
            </OreCalloutBanner>
          </MaskReveal>
          <div className="grid grid-cols-1 md:grid-cols-4 gap-4">
            {Object.entries(MOTION_PROMPT_SPECS).map(([key, spec], idx) => (
              <StaggerItem key={key} index={idx}>
                <OreCard surface="panel" spotlight sheen className="space-y-2 h-full">
                  <div className="flex items-center justify-between">
                    <OreTag tone="primary">{spec.pack}</OreTag>
                    <span className="text-xs font-mono text-[#d0d1d4]">{spec.durationMs}ms</span>
                  </div>
                  <div className="text-base font-medium text-white">{spec.name}</div>
                  <div className="text-xs font-mono text-[#b1b2b5]">{spec.easing}</div>
                </OreCard>
              </StaggerItem>
            ))}
          </div>
          <OreCard surface="sunken" className="flex items-center justify-between">
            <span className="text-sm text-[#e6e8eb]">lp3 Kinetic Ease-Out Counter 实时演示</span>
            <span className="text-3xl ore-pixel-font text-[#a0e081]">
              <KineticCounter value={128460} suffix="+" />
            </span>
          </OreCard>
        </div>
      )}

      {tab === "overlays" && (
        <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
          <OreCard surface="panel" header={<span>浮层动效（Spring Pop / Drawer Overshoot）</span>}>
            <div className="space-y-5">
              <div className="grid grid-cols-2 gap-3">
                <OreButton variant="primary" fullWidth onClick={() => setDialogOpen(true)}>
                  打开居中弹簧 Dialog
                </OreButton>
                <OreButton variant="realms" fullWidth onClick={() => setDrawerOpen(true)}>
                  打开侧边 Overshoot Drawer
                </OreButton>
              </div>
              <div className="flex items-center gap-6 pt-2">
                <div className="flex items-center gap-3">
                  <OreSpinner />
                  <span className="text-xs text-[#d0d1d4]">8 格像素追逐 Spinner</span>
                </div>
                <div className="flex-1 space-y-2">
                  <OreSkeleton className="h-3 w-full" />
                  <OreSkeleton className="h-3 w-2/3" />
                </div>
              </div>
            </div>
          </OreCard>

          <OreCard surface="panel" header={<span>手风琴 Accordion（225ms 弹簧旋转）</span>}>
            <OreAccordion
              items={[
                {
                  id: "a1",
                  question: "为什么重构后与真正的 OreUI 完全一致？",
                  answer:
                    "修正了外黑框包裹 4px inset 底部唇边、底对齐顶凸 4px 带 I/O 像素符的 Switch、共享黑缝下沉式 Tabs 与 4px 顶凹陷输入框等核心细节，与 nsh-oreui 保持数学级一致。",
                },
              ]}
            />
          </OreCard>
        </div>
      )}

      <OreDialog
        open={dialogOpen}
        onClose={() => setDialogOpen(false)}
        title="OreUI Bedrock 弹窗（Light NavigationBar 标题头）"
        subtitle="scale 0.90 → 1.0 · 275ms cubic-bezier(0.34, 1.56, 0.64, 1)"
        footer={
          <>
            <OreButton variant="secondary" onClick={() => setDialogOpen(false)}>
              取消
            </OreButton>
            <OreButton variant="primary" onClick={() => setDialogOpen(false)}>
              确认
            </OreButton>
          </>
        }
      >
        <p className="text-sm text-[#e6e8eb]">
          弹窗头部复刻 Bedrock 1.27 浅灰 `#E6E8EB` + 4px 底部唇边标题栏，支持 Esc 键关闭。
        </p>
      </OreDialog>

      <OreDrawer
        open={drawerOpen}
        onClose={() => setDrawerOpen(false)}
        title="Edge Drawer Overshoot (400ms)"
      >
        <p className="text-sm text-[#e6e8eb]">
          使用 Bedrock 1.27 400ms 滑动过冲曲线，适合配置抽屉与推送调试面板。
        </p>
      </OreDrawer>
    </div>
  );
}
