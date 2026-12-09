import type { en } from './en';

export const vi: typeof en = {
  validation: {
    category: 'Hãy chọn một chủ đề.',
    messageShort_one: 'Hãy viết ít nhất {{count}} ký tự.',
    messageShort_other: 'Hãy viết ít nhất {{count}} ký tự.',
    email: 'Hãy nhập email hợp lệ để chúng tôi có thể trả lời.',
  },
  title: 'Liên hệ hỗ trợ',
  contactRow: 'Liên hệ hỗ trợ',
  feedbackRow: 'Gửi góp ý',
  intro: 'Hãy cho chúng tôi biết chuyện gì đã xảy ra, chúng tôi sẽ trả lời qua email.',
  category: 'Chủ đề',
  categories: {
    ACCOUNT: 'Tài khoản',
    BILLING: 'Thanh toán',
    SAFETY: 'An toàn',
    BUG: 'Lỗi',
    FEEDBACK: 'Góp ý',
    OTHER: 'Khác',
  },
  safetyHint:
    'Để báo cáo một thành viên, hãy mở hồ sơ hoặc cuộc trò chuyện của họ và chọn Báo cáo: cách này gửi cho chúng tôi bằng chứng cần thiết.',
  message: 'Nội dung',
  messagePlaceholder: 'Mô tả vấn đề hoặc chia sẻ ý tưởng của bạn…',
  email: 'Email',
  emailOptional: 'Email (để chúng tôi trả lời)',
  deviceNote: 'Chúng tôi đính kèm phiên bản ứng dụng, nền tảng và ngôn ngữ để dễ kiểm tra hơn.',
  submit: 'Gửi',
  sent: {
    title: 'Đã gửi tin nhắn',
    body: 'Cảm ơn bạn! Chúng tôi đã nhận được tin nhắn và gửi email xác nhận cho bạn. Chúng tôi sẽ trả lời sớm nhất có thể.',
  },
  screenshot: {
    label: 'Ảnh chụp màn hình (không bắt buộc)',
    add: 'Thêm ảnh chụp màn hình',
    remove: 'Xóa ảnh chụp màn hình',
    hint: 'Chỉ đội hỗ trợ của chúng tôi nhìn thấy ảnh này.',
  },
  errors: {
    RATE_LIMITED: 'Hôm nay bạn đã gửi nhiều yêu cầu. Vui lòng thử lại vào ngày mai.',
    INVALID_ATTACHMENT: 'Không đính kèm được ảnh chụp màn hình. Hãy xóa hoặc chọn lại ảnh.',
    SCREENSHOT_TOO_LARGE: 'Ảnh chụp màn hình quá lớn (tối đa 5 MB).',
  },
};
