// The bordered styles of a field that its plain cases leave out.
import UIKit

private func bordered(_ name: String, _ style: UITextField.BorderStyle) -> Spec {
  Spec(kind: "text-field", variant: name, source: "UITextField.BorderStyle.\(name)", states: [[], ["disabled"]], frame: CGSize(width: 160, height: 0),
       make: {
         let field = UITextField()
         field.text = "Text"
         field.borderStyle = style
         return field
       })
}

let variantSpecs = [bordered("line", .line), bordered("bezel", .bezel)]
