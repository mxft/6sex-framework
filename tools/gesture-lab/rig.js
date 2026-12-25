// Classic script. Positions and dimensions are metres, Y up, forward along -Z.
globalThis.createRig = function createRig(scene) {
  const V = THREE.Vector3;
  const right = new V(1, 0, 0), up = new V(0, 1, 0), back = new V(0, 0, 1);
  const model = new THREE.Group();
  model.name = "Gesture mannequin";
  scene.add(model);

  function clay(color, roughness = 0.63) {
    return new THREE.MeshStandardMaterial({ color, roughness, metalness: 0.025 });
  }
  const porcelain = clay(0xb7c9db), slate = clay(0x899fb8), hinge = clay(0x536982);
  const amber = clay(0xffae57, 0.51), honey = clay(0xd78036, 0.57);
  const upholstery = clay(0x2d4059), stand = clay(0x1b2b40, 0.44);
  function mesh(geometry, material, parent = model) {
    const m = new THREE.Mesh(geometry, material);
    m.castShadow = m.receiveShadow = true;
    parent.add(m);
    return m;
  }

  // Closed elliptical rings along a cubic B-spline. Each control point is
  // [height, half width, half depth, depth offset]. Limb heights are fractions.
  function loft(rows, exponent = 1, sides = 32) {
    const vertices = [], indices = [];
    const power = v => Math.sign(v) * Math.pow(Math.abs(v), exponent);
    const row = i => rows[Math.max(0, Math.min(i, rows.length - 1))];
    for (let i = -1; i < rows.length; i++) {
      for (let k = 0; k < 4; k++) {
        const t = k / 4, u = 1 - t;
        const weights = [u ** 3, 4 - 6 * t * t + 3 * t ** 3, 4 - 6 * u * u + 3 * u ** 3, t ** 3];
        const [y, rx, rz, offset] = [0, 1, 2, 3].map(d =>
          weights.reduce((sum, w, j) => sum + w * (row(i + j - 1)[d] ?? 0), 0) / 6
        );
        const start = vertices.length / 3;
        for (let j = 0; j < sides; j++) {
          const a = j * Math.PI * 2 / sides;
          vertices.push(rx * power(Math.cos(a)), y, offset + rz * power(Math.sin(a)));
          if (start) {
            const b = start + j, c = start + (j + 1) % sides;
            indices.push(b - sides, b, c, b - sides, c, c - sides);
          }
        }
      }
    }
    const last = vertices.length / 3 - sides;
    for (let j = 1; j < sides - 1; j++) indices.push(last, last + j + 1, last + j);
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(vertices, 3));
    geometry.setIndex(indices);
    geometry.computeVertexNormals();
    return geometry;
  }

  const x = new V(), y = new V(), z = new V(), frame = new THREE.Matrix4();
  function align(m, origin, axis, across = right) {
    y.copy(axis).normalize();
    z.crossVectors(across, y);
    if (z.lengthSq() < 1e-8) z.crossVectors(Math.abs(y.z) < 0.9 ? back : up, y);
    z.normalize();
    x.crossVectors(y, z);
    m.position.copy(origin);
    m.quaternion.setFromRotationMatrix(frame.makeBasis(x, y, z));
  }
  const direction = new V();
  function segment(m, a, b, across) {
    direction.subVectors(b, a);
    m.scale.y = direction.length();
    align(m, a, direction, across);
  }

  const sphere = new THREE.SphereGeometry(1, 32, 24);
  function joint(material, radius) {
    const m = mesh(sphere, material);
    m.scale.setScalar(radius);
    return m;
  }

  const base = mesh(loft([
    [0, 0, 0], [0, .225, .155], [.01, .235, .165], [.045, .232, .163],
    [.305, .205, .14], [.323, .195, .13], [.323, 0, 0],
  ], .24, 64), stand);
  const seat = mesh(loft([
    [0, 0, 0], [0, .275, .2], [.01, .289, .212], [.065, .29, .21],
    [.087, .278, .2], [.09, .235, .165], [.09, 0, 0],
  ], .31, 64), upholstery);
  const pelvis = mesh(loft([
    [-.105, 0, 0], [-.10, .145, .105], [-.035, .173, .132],
    [.058, .161, .123], [.098, .131, .103], [.10, 0, 0],
  ], .85), slate);
  const waist = mesh(loft([
    [0, 0, 0], [.2, .125, .091], [.66, .129, .099], [1.32, .121, .095], [1.5, 0, 0],
  ]), hinge);
  const chest = mesh(loft([
    [-.18, 0, 0], [-.14, .127, .095], [.08, .137, .102], [.55, .165, .119, -.009],
    [.81, .178, .108], [.93, .165, .085], [1.02, .08, .065], [1.05, 0, 0],
  ], .89), porcelain);
  const neck = mesh(loft([
    [-.52, 0, 0], [-.18, .066, .068], [.28, .054, .055], [.78, .052, .05], [.88, 0, 0],
  ]), slate);
  const head = mesh(loft([
    [-.115, 0, 0, -.057], [-.111, .044, .044, -.048], [-.062, .069, .084, -.021],
    [.01, .086, .106], [.072, .084, .10, .01], [.111, .052, .063, .011], [.122, 0, 0, .009],
  ], .88, 48), porcelain);

  const thigh = loft([
    [-.21, 0, 0], [-.16, .089, .087], [.12, .096, .095], [.69, .073, .075],
    [.91, .062, .066], [1.04, .045, .047], [1.06, 0, 0],
  ]);
  const shin = loft([
    [.01, 0, 0], [.04, .056, .054], [.24, .061, .07, .01], [.61, .043, .048, .008],
    [.98, .032, .036], [1.05, 0, 0],
  ]);
  const foot = loft([
    [0, 0, 0, -.064], [.001, .052, .137, -.064], [.039, .055, .137, -.064],
    [.065, .049, .114, -.045], [.085, .043, .06], [.104, .03, .04], [.105, 0, 0],
  ], .7);
  function leg(side) {
    const upper = mesh(thigh, slate), knee = joint(hinge, .056);
    const lower = mesh(shin, slate), shoe = mesh(foot, hinge);
    const end = new V(), ankle = new V();
    return (hip, knees, across) => {
      end.copy(knees).addScaledVector(across, side * .143);
      ankle.copy(end).addScaledVector(back, -.045).addScaledVector(across, side * .019);
      ankle.y = .076;
      segment(upper, hip, end, across);
      knee.position.copy(end);
      segment(lower, end, ankle, across);
      align(shoe, ankle, up, across);
      shoe.position.y = 0;
      shoe.rotateY(-side * .14);
      return end;
    };
  }
  const leftLeg = leg(-1), rightLeg = leg(1);

  const deltoid = loft([
    [-.225, 0, 0], [-.194, .049, .053], [-.045, .073, .074], [.19, .067, .071],
    [.65, .051, .056], [.91, .043, .045], [.98, .032, .034], [.99, 0, 0],
  ]);
  const forearm = loft([
    [.01, 0, 0], [.055, .043, .041], [.25, .048, .052], [.64, .037, .037],
    [.946, .033, .023], [.977, .031, .021], [.985, 0, 0],
  ]);
  const palm = loft([
    [-.105, 0, 0], [-.04, .027, .018], [.29, .039, .024], [.77, .045, .020],
    [.99, .043, .016], [1.09, .033, .012], [1.12, 0, 0],
  ], .79);
  const finger = loft([
    [-.008, 0, 0], [-.005, .01, .01], [.021, .0105, .0105], [.038, .0093, .0093, .001],
    [.059, .0085, .0085, .004], [.076, .008, .008, .009], [.082, 0, 0, .011],
  ], 1, 16);
  function arm(color, inset, side) {
    const upper = mesh(deltoid, color), elbow = joint(inset, .042);
    const lower = mesh(forearm, color), wrist = joint(inset, .024);
    const hand = new THREE.Group();
    model.add(hand);
    const pad = mesh(palm, color, hand);
    pad.scale.y = .09;
    for (let i = 0; i < 4; i++) {
      const digit = mesh(finger, color, hand);
      digit.position.set(.032 - .0213 * i, [.089, .094, .091, .084][i], 0);
      digit.scale.setScalar([.98, 1.055, .98, .83][i]);
      digit.rotation.z = [-.07, -.018, .035, .12][i];
    }
    const thumb = mesh(finger, color, hand);
    thumb.position.set(.026, .023, .008);
    thumb.rotation.set(.24, 0, -.56);
    thumb.scale.set(1.3, .88, 1.3);
    return (shoulder, bend, base, along, across, width) => {
      segment(upper, shoulder, bend, across);
      elbow.position.copy(bend);
      segment(lower, bend, base, across);
      wrist.position.copy(base);
      align(hand, base, along, across);
      hand.scale.set(width / .064, along.length() / .09, side);
    };
  }
  const leftArm = arm(porcelain, hinge, -1), rightArm = arm(amber, honey, 1);
  const collar = joint(slate, .06);
  const hipsAxis = new V(), shoulderAxis = new V();
  const along = new V(), across = new V();
  const restWrist = new V(), restElbow = new V(), reach = new V(), pole = new V();
  return function update(points) {
    const [hip, lHip, rHip, knees, mid, ribs, lShoulder, neckBase, crown,
      clavicle, shoulder, bend, wrist, index, pinky] = points;
    hipsAxis.subVectors(rHip, lHip).normalize();
    shoulderAxis.subVectors(clavicle, lShoulder).normalize();
    align(base, hip, up, hipsAxis);
    base.position.y = 0;
    base.position.z -= .04;
    align(seat, hip, up, hipsAxis);
    seat.position.y = hip.y - .19;
    seat.position.z -= .04;
    align(pelvis, hip, up, hipsAxis);
    segment(waist, hip, mid, hipsAxis);
    segment(chest, mid, neckBase, shoulderAxis);
    segment(neck, neckBase, crown, shoulderAxis);
    align(head, crown, direction.subVectors(crown, ribs), shoulderAxis);
    collar.position.lerpVectors(clavicle, shoulder, .66);
    const lKnee = leftLeg(lHip, knees, hipsAxis);
    rightLeg(rHip, knees, hipsAxis);

    // Keep the resting hand planted while the chest leans and turns.
    restWrist.lerpVectors(lHip, lKnee, .5).addScaledVector(up, .105);
    reach.subVectors(restWrist, lShoulder);
    const length = Math.max(.001, reach.length());
    reach.normalize();
    const projection = (.294 ** 2 - .26 ** 2 + length ** 2) / (2 * length);
    const radius = Math.sqrt(Math.max(0, .294 ** 2 - projection ** 2));
    pole.copy(back).addScaledVector(hipsAxis, -.55).addScaledVector(up, -.3);
    pole.addScaledVector(reach, -pole.dot(reach)).normalize();
    restElbow.copy(lShoulder).addScaledVector(reach, projection).addScaledVector(pole, radius);
    along.subVectors(lKnee, lHip).normalize().multiplyScalar(.09);
    leftArm(lShoulder, restElbow, restWrist, along, hipsAxis, .064);

    along.lerpVectors(index, pinky, .5).sub(wrist);
    across.subVectors(index, pinky);
    rightArm(shoulder, bend, wrist, along, across, across.length());
  };
};

