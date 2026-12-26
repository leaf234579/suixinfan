import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { GLTFLoader } from "three/examples/jsm/loaders/GLTFLoader.js";
import modelUrl from "../assets/model.glb?url";
import catImg from "../assets/cat.png";

interface Ball3DProps {
  onExpand: () => void;
}

/**
 * 3D 悬浮球：加载 GLB 模型（src/assets/model.glb），自动适配镜头，缓慢自转 + 浮动
 * 上方带薰衣草艺术字体标语「翻你想翻的！」，模型加载失败时回退到 2D 猫球
 */
export default function Ball3D({ onExpand }: Ball3DProps) {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const [fallback, setFallback] = useState(false);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;

    let renderer: THREE.WebGLRenderer;
    try {
      renderer = new THREE.WebGLRenderer({ canvas, alpha: true, antialias: true });
    } catch {
      setFallback(true);
      return;
    }
    renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    renderer.setSize(44, 44, false);
    renderer.setClearColor(0x000000, 0);

    const scene = new THREE.Scene();
    const camera = new THREE.PerspectiveCamera(35, 1, 0.1, 100);
    camera.position.set(0, 0.3, 3.2);

    // 柔和光照：环境光 + 半球光 + 主方向光
    scene.add(new THREE.AmbientLight(0xffffff, 1.6));
    const hemi = new THREE.HemisphereLight(0xffffff, 0xb8a9c9, 1.1);
    scene.add(hemi);
    const dir = new THREE.DirectionalLight(0xffffff, 2.0);
    dir.position.set(2, 3, 2);
    scene.add(dir);

    let group: THREE.Group | null = null;
    let raf = 0;
    let disposed = false;

    const cleanup = () => {
      disposed = true;
      cancelAnimationFrame(raf);
      scene.traverse((obj) => {
        const mesh = obj as THREE.Mesh;
        if (mesh.geometry) mesh.geometry.dispose();
        const mat = mesh.material as THREE.Material | THREE.Material[] | undefined;
        if (Array.isArray(mat)) mat.forEach((m) => m.dispose());
        else if (mat) mat.dispose();
      });
      renderer.dispose();
    };

    // 自动适配：按包围盒缩放居中
    const fitModel = (root: THREE.Group) => {
      const box = new THREE.Box3().setFromObject(root);
      const size = box.getSize(new THREE.Vector3());
      const center = box.getCenter(new THREE.Vector3());
      const maxDim = Math.max(size.x, size.y, size.z) || 1;
      const scale = 1.6 / maxDim;
      root.scale.setScalar(scale);
      root.position.sub(center.multiplyScalar(scale));
      root.position.y += 0.15;
    };

    const animate = () => {
      if (disposed) return;
      raf = requestAnimationFrame(animate);
      if (group) {
        group.rotation.y += 0.008;
        group.position.y = Math.sin(Date.now() / 1400) * 0.06;
      }
      renderer.render(scene, camera);
    };

    new GLTFLoader().load(
      modelUrl,
      (gltf) => {
        if (disposed) return;
        group = gltf.scene;
        fitModel(group);
        scene.add(group);
      },
      undefined,
      () => {
        if (disposed) return;
        setFallback(true);
        cleanup();
      }
    );
    animate();

    return cleanup;
  }, []);

  const label = (
    <div className="ball-label" data-tauri-drag-region onClick={onExpand}>
      翻你想翻的！
    </div>
  );

  if (fallback) {
    return (
      <div className="ball-stage-column" data-tauri-drag-region>
        {label}
        <div className="ball-sway" data-tauri-drag-region title="拖动移动 · 点击展开">
          <div className="ball-circle" data-tauri-drag-region onClick={onExpand}>
            <img src={catImg} alt="随心翻" data-tauri-drag-region draggable={false} />
          </div>
        </div>
        <button
          data-tauri-drag-cancel
          className="ball-expand-hint"
          title="展开主浮窗"
          aria-label="展开主浮窗"
          onClick={onExpand}
        >
          ↗
        </button>
      </div>
    );
  }

  return (
    <div className="ball-stage-column" data-tauri-drag-region>
      {label}
      <div data-tauri-drag-region title="拖动移动 · 点击展开" onClick={onExpand}>
        <canvas
          ref={canvasRef}
          data-tauri-drag-region
          style={{ width: 44, height: 44, display: "block" }}
        />
      </div>
      <button
        data-tauri-drag-cancel
        className="ball-expand-hint"
        title="展开主浮窗"
        aria-label="展开主浮窗"
        onClick={onExpand}
      >
        ↗
      </button>
    </div>
  );
}
