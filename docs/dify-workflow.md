# Hướng dẫn dựng Dify Workflow cho Lăng Kính (5 phút)

Ứng dụng **Lăng Kính** chỉ cần **1 Dify Workflow duy nhất** để xử lý cả hai chế độ:
- **Sửa văn bản bôi đen / nhập tay (`input_type = "text"`)**
- **Chụp vùng màn hình (`input_type = "image"`)**

Workflow tự động nhận diện đầu vào là **tiếng Anh / Vinglish** (để sửa lỗi) hay **tiếng Việt** (để dịch sang 3 sắc thái tiếng Anh).

---

## Bước 1: Tạo Workflow mới trên Dify

1. Đăng nhập Dify (Cloud hoặc Self-host) → **Studio** → **Create from Blank** → chọn **Workflow**.
2. Đặt tên: `LangKinh-English-Polish`.

---

## Bước 2: Cấu hình Node `Start` (Đầu vào)

Tạo đúng **3 biến đầu vào** sau (chú ý viết đúng chính tả tên biến):

| Tên biến | Kiểu (`Type`) | Bắt buộc | Ghi chú |
| --- | --- | --- | --- |
| `input_type` | `String` (hoặc `Select` gồm `text`, `image`) | Có | Giá trị app gửi lên là `"text"` hoặc `"image"` |
| `raw_text` | `Paragraph` (hoặc `String`) | Không | Dùng khi `input_type == "text"` |
| `screenshot` | `Single File` (chỉ bật `Image`) | Không | Dùng khi `input_type == "image"` |

---

## Bước 3: Thêm Node `IF/ELSE` phân nhánh

- **Condition (IF)**: `Start.input_type` `is` `image`
  - **Nhánh `IF` (Ảnh)** → nối vào **Node LLM Vision** (Bước 4).
  - **Nhánh `ELSE` (Chữ)** → nối thẳng vào **Node LLM Chính** (Bước 5).

---

## Bước 4: Cấu hình Node LLM Vision (cho nhánh `IF`)

- **Model**: Chọn model có Vision nhanh & chính xác (khuyên dùng `gemini-2.5-flash` hoặc `gpt-4o-mini`).
- **Vision**: Bật **Vision** và chọn biến đầu vào `Start.screenshot`.
- **System / User Prompt**:

```text
Bạn là bộ trích xuất văn bản từ ảnh chụp màn hình.
Hãy đọc toàn bộ đoạn tiếng Anh hoặc tiếng Việt trọng tâm trong ảnh (bỏ qua icon, thanh công cụ hoặc nhiễu giao diện).
Nếu ảnh là đoạn chat/email, tóm tắt thêm 1 câu ngắn về ngữ cảnh nếu thấy rõ.

Trả về đúng định dạng:
TEXT: <chép nguyên văn đoạn chữ trong ảnh>
CONTEXT: <ngữ cảnh ngắn gọn nếu có, hoặc "Không rõ">
```

---

## Bước 5: Cấu hình Node LLM Chính (Structured Output JSON)

Cả đầu ra của **Node LLM Vision** (nhánh `IF`) và nhánh `ELSE` cùng nối vào **Node LLM Chính** này (hoặc đặt mỗi nhánh 1 Node LLM Chính cùng prompt nếu bản Dify của bạn không cho nối gộp 2 nhánh trước 1 node, rồi gộp ở node `Variable Aggregator` trước `End`).

### Cách nối gọn nhất trên Dify:
1. Đặt 1 **Variable Aggregator** (hoặc nối trực tiếp nếu dùng chung):
   - Hoặc dùng 1 **Node LLM Chính** đặt sau **IF/ELSE**? *Lưu ý trên Dify*: mỗi nhánh `IF` và `ELSE` nối vào 1 node trung gian hoặc dùng **2 Node LLM Chính** giống nhau rồi nối vào **2 Node `End`** (hoặc gộp bằng **Variable Aggregator** → 1 Node `End`). Cách đơn giản nhất là **IF -> LLM Vision -> LLM Chính A -> End A** và **ELSE -> LLM Chính B -> End B**.
2. Bật **Structured Output** (hoặc JSON Mode) trên Node LLM Chính với **JSON Schema** sau:

```json
{
  "type": "object",
  "properties": {
    "detected_text": { "type": "string" },
    "natural": { "type": "string" },
    "concise": { "type": "string" },
    "polite": { "type": "string" },
    "explanation_vi": {
      "type": "array",
      "items": { "type": "string" }
    }
  },
  "required": ["detected_text", "natural", "concise", "polite", "explanation_vi"]
}
```

### Prompt chuẩn cho Node LLM Chính:

```text
Bạn là chuyên gia chỉnh sửa tiếng Anh bản xứ dành cho người Việt (Vinglish → Native English).

Đầu vào có thể là:
1. Tiếng Anh (hoặc Vinglish có lỗi ngữ pháp, từ vựng, cách diễn đạt dịch sát từ tiếng Việt) → giữ nguyên ý gốc và viết lại thành 3 sắc thái tốt hơn.
2. Tiếng Việt (hoặc Việt-Anh lẫn lộn) → dịch chuẩn xác ý sang 3 sắc thái tiếng Anh tự nhiên.

Hãy trả về JSON hợp lệ gồm đúng 5 trường:
- "detected_text": Nội dung gốc đầu vào (nếu đến từ ảnh, giữ nguyên văn đoạn chữ đã trích xuất).
- "natural": Phiên bản tự nhiên như người bản xứ dùng hàng ngày trong giao tiếp/Slack/Teams.
- "concise": Phiên bản ngắn gọn, súc tích nhất có thể nhưng vẫn đủ ý.
- "polite": Phiên bản lịch sự, chuyên nghiệp dùng cho email hoặc nói chuyện với sếp/khách hàng.
- "explanation_vi": Mảng gồm 1 đến 3 gạch đầu dòng ngắn gọn bằng tiếng Việt giải thích lỗi ngữ pháp/Vinglish đã sửa hoặc lưu ý sắc thái lựa chọn từ.

Input đầu vào:
{{#Start.raw_text#}}
(Nếu đi từ nhánh ảnh thì thay bằng output của Node Vision: {{#Vision_LLM.text#}})
```

---

## Bước 6: Cấu hình Node `End`

- Tạo biến output tên `result_image` (nhánh ảnh) và `result_text` (nhánh văn bản) trỏ vào **`structured_output`** (hoặc `text` nếu không bật Structured Output) của Node LLM Chính tương ứng. *(Dify yêu cầu các node `End` trong cùng workflow không đặt trùng tên biến output).*
- *Hoặc import nhanh:* Dùng trực tiếp file đã cấu hình sẵn [[DEV]_LangKinh_complete.ifpkg](%5BDEV%5D_LangKinh_complete.ifpkg) (hoặc [LangKinh_dify_dsl.yaml](LangKinh_dify_dsl.yaml)) trong thư mục `docs/` rồi Publish ngay.
- *Lưu ý:* App **Lăng Kính** tự động nhận cả JSON trả về trực tiếp ở `outputs` lẫn JSON chuỗi/markdown bọc trong `outputs.result`, `outputs.result_image`, `outputs.result_text`.

---

## Bước 7: Lấy API Key & Kết nối với Lăng Kính

1. Bấm **Publish** ở góc phải trên Dify Workflow.
2. Vào mục **API Access** ở thanh bên trái → bấm **API Key** → tạo key mới (`app-...`).
3. Mở **Lăng Kính** từ khay hệ thống (System Tray) → **Cài đặt...**:
   - **Base URL**: `https://api.dify.ai/v1` (hoặc URL server Dify self-host của bạn kèm `/v1`).
   - **API Key**: dán `app-...`.
   - Bỏ tick **Chế độ Mock**.
   - Bấm **Kiểm tra kết nối** → **Lưu**.
