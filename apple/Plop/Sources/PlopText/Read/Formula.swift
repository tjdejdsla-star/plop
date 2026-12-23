/// 수식을 보통 글로. 조판하지 않고 소리 내어 읽을 수 있는 한 줄로 푼다: \frac{a}{b} → a/b, x^2 → x², \times → ×
nonisolated enum Formula {
    static func plain(_ tex: String) -> String {
        guard tex.contains(where: { "\\^_{}".contains($0) }) else { return squeeze(tex) }
        var r = Reader(text: Array(tex.unicodeScalars.prefix(4_000)))
        return squeeze(r.read(until: nil, deep: 0))
    }

    private static func squeeze(_ s: String) -> String {
        s.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private struct Reader {
        let text: [Unicode.Scalar]
        var i = 0

        mutating func read(until end: Unicode.Scalar?, deep: Int) -> String {
            var out = ""
            while i < text.count {
                let c = text[i]
                if c == end { i += 1; return out }
                i += 1
                switch c {
                case "\\": out += command(deep)
                case "{": out += deep < 40 ? read(until: "}", deep: deep + 1) : ""
                case "}", "&": break
                case "^": out += small(argument(deep), Formula.raised, "^")
                case "_": out += small(argument(deep), Formula.lowered, "_")
                case "~": out += " "
                case "'": out += "′"
                default: out.unicodeScalars.append(c)
                }
            }
            return out
        }

        /// 다음 한 덩이: { … } 나 글자 하나, 명령 하나.
        mutating func argument(_ deep: Int) -> String {
            while i < text.count, text[i] == " " { i += 1 }
            guard i < text.count, deep < 40 else { return "" }
            let c = text[i]
            i += 1
            if c == "{" { return read(until: "}", deep: deep + 1) }
            if c == "\\" { return command(deep + 1) }
            return String(Character(c))
        }

        private mutating func command(_ deep: Int) -> String {
            guard i < text.count else { return "" }
            var name = ""
            while i < text.count, text[i].isLatinWord, !("0"..."9").contains(text[i]) {
                name.unicodeScalars.append(text[i])
                i += 1
            }
            if name.isEmpty {
                let c = text[i]
                i += 1
                return c == "\\" ? "\n" : ",;:! ".unicodeScalars.contains(c) ? " " : String(Character(c))
            }
            switch name {
            case "frac", "dfrac", "tfrac", "cfrac":
                let a = argument(deep), b = argument(deep)
                return "\(group(a))/\(group(b))"
            case "sqrt":
                if i < text.count, text[i] == "[" {
                    i += 1
                    let n = read(until: "]", deep: deep + 1)
                    return small(n, Formula.raised, "") + "√" + group(argument(deep))
                }
                return "√" + group(argument(deep))
            case "text", "mathrm", "mathbf", "mathit", "mathbb", "mathcal", "operatorname", "textbf", "textit", "boldsymbol", "bar", "vec", "hat", "overline", "underline", "tilde", "boxed", "mathsf":
                return argument(deep)
            case "left", "right", "big", "Big", "bigg", "Bigg", "displaystyle", "limits", "quad", "qquad", "nonumber", "hspace": return name.hasSuffix("quad") ? "  " : ""
            case "begin", "end", "tag", "label":
                _ = argument(deep)
                return name == "end" ? "\n" : ""
            default: return Formula.symbols[name] ?? name
            }
        }

        private func group(_ s: String) -> String {
            let simple = s.unicodeScalars.allSatisfy { $0.isWordPart || $0 == "." || $0 == "√" || $0 == " " && s.hasHangul } || s.hasPrefix("(") && s.hasSuffix(")")
            return simple ? s : "(\(s))"
        }

        /// 위아래 작은 글자. 그런 글자가 없으면 괄호로 묶는다.
        private func small(_ s: String, _ map: [Character: Character], _ sign: String) -> String {
            let done = s.map { map[$0] }
            if done.allSatisfy({ $0 != nil }) { return String(done.compactMap(\.self)) }
            return sign + (s.count == 1 ? s : "(\(s))")
        }
    }

    private static let raised: [Character: Character] = [
        "0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹", "+": "⁺", "-": "⁻", "=": "⁼",
        "(": "⁽", ")": "⁾", "n": "ⁿ", "i": "ⁱ", "a": "ᵃ", "b": "ᵇ", "c": "ᶜ", "d": "ᵈ", "e": "ᵉ", "k": "ᵏ", "m": "ᵐ", "p": "ᵖ", "t": "ᵗ", "x": "ˣ", "y": "ʸ",
        "T": "ᵀ", "∘": "°", "°": "°", "′": "′", " ": " ",
    ]
    private static let lowered: [Character: Character] = [
        "0": "₀", "1": "₁", "2": "₂", "3": "₃", "4": "₄", "5": "₅", "6": "₆", "7": "₇", "8": "₈", "9": "₉", "+": "₊", "-": "₋", "=": "₌",
        "(": "₍", ")": "₎", "a": "ₐ", "e": "ₑ", "i": "ᵢ", "j": "ⱼ", "k": "ₖ", "m": "ₘ", "n": "ₙ", "o": "ₒ", "p": "ₚ", "r": "ᵣ", "s": "ₛ", "t": "ₜ", "u": "ᵤ", "v": "ᵥ", "x": "ₓ", " ": " ",
    ]
    private static let symbols: [String: String] = [
        "times": "×", "cdot": "·", "div": "÷", "pm": "±", "mp": "∓", "le": "≤", "leq": "≤", "ge": "≥", "geq": "≥", "ne": "≠", "neq": "≠", "approx": "≈",
        "equiv": "≡", "sim": "∼", "propto": "∝", "infty": "∞", "sum": "∑", "prod": "∏", "int": "∫", "partial": "∂", "nabla": "∇", "to": "→", "rightarrow": "→",
        "Rightarrow": "⇒", "implies": "⇒", "leftarrow": "←", "leftrightarrow": "↔", "iff": "⇔", "mapsto": "↦", "in": "∈", "notin": "∉", "subset": "⊂", "subseteq": "⊆",
        "cup": "∪", "cap": "∩", "emptyset": "∅", "forall": "∀", "exists": "∃", "neg": "¬", "land": "∧", "lor": "∨", "dots": "…", "ldots": "…", "cdots": "⋯",
        "circ": "∘", "degree": "°", "angle": "∠", "perp": "⊥", "parallel": "∥", "therefore": "∴", "because": "∵", "prime": "′", "ast": "∗", "star": "⋆",
        "alpha": "α", "beta": "β", "gamma": "γ", "delta": "δ", "epsilon": "ε", "varepsilon": "ε", "zeta": "ζ", "eta": "η", "theta": "θ", "iota": "ι", "kappa": "κ",
        "lambda": "λ", "mu": "μ", "nu": "ν", "xi": "ξ", "pi": "π", "rho": "ρ", "sigma": "σ", "tau": "τ", "upsilon": "υ", "phi": "φ", "varphi": "φ", "chi": "χ",
        "psi": "ψ", "omega": "ω", "Gamma": "Γ", "Delta": "Δ", "Theta": "Θ", "Lambda": "Λ", "Xi": "Ξ", "Pi": "Π", "Sigma": "Σ", "Phi": "Φ", "Psi": "Ψ", "Omega": "Ω",
        "langle": "⟨", "rangle": "⟩", "lfloor": "⌊", "rfloor": "⌋", "lceil": "⌈", "rceil": "⌉", "mid": "|", "vert": "|", "ell": "ℓ", "hbar": "ℏ", "Re": "ℜ", "Im": "ℑ",
        "sin": "sin", "cos": "cos", "tan": "tan", "log": "log", "ln": "ln", "lim": "lim", "max": "max", "min": "min", "exp": "exp",
    ]
}
